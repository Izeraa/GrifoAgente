//! Integração controlada com o Git do sistema e memória histórica no SQLite.
//!
//! A inspeção e sincronização usam comandos fixos, sem shell. A sincronização
//! grava apenas metadados e relações commit/arquivo no banco do Grifo; não
//! altera arquivos, branches ou commits do repositório. A raiz Git precisa ser
//! exatamente a pasta autorizada pelo usuário.

use crate::system::git_history::{self, GitCommitRecord};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MAX_OUTPUT: usize = 20_000;

fn git_command() -> Command {
    let mut command = Command::new("git");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG",
        "GIT_CONFIG_PARAMETERS",
        "GIT_PREFIX",
    ] {
        command.env_remove(key);
    }
    command.env("GIT_TERMINAL_PROMPT", "0");
    command
}

fn canonical_repo_root(workspace: &str) -> Result<PathBuf, String> {
    let root = Path::new(workspace)
        .canonicalize()
        .map_err(|e| format!("Pasta autorizada indisponível: {e}"))?;
    if !root.is_dir() {
        return Err("A pasta autorizada não é um diretório.".into());
    }
    let output = git_command()
        .arg("-C")
        .arg(&root)
        .args(["rev-parse", "--show-toplevel"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            format!("Não foi possível iniciar Git. Instale o Git e tente novamente: {e}")
        })?;
    if !output.status.success() {
        return Err("A pasta autorizada não é um repositório Git.".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let git_root = Path::new(text.trim())
        .canonicalize()
        .map_err(|e| format!("Não foi possível resolver a raiz Git: {e}"))?;
    if git_root != root {
        return Err("Por segurança, a raiz do repositório Git precisa ser exatamente a pasta autorizada. O Grifo não acessará um repositório pai ou externo.".into());
    }
    Ok(root)
}

fn run_git(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut child = git_command()
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        .env("PAGER", "cat")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Falha ao executar Git: {e}"))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Não foi possível capturar a saída do Git.".to_string())?;
    let mut bytes = Vec::with_capacity(MAX_OUTPUT + 1);
    let read_result = stdout
        .by_ref()
        .take((MAX_OUTPUT + 1) as u64)
        .read_to_end(&mut bytes);
    drop(stdout);
    if let Err(error) = read_result {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("Falha ao ler a saída do Git: {error}"));
    }

    let truncated = bytes.len() > MAX_OUTPUT;
    if truncated {
        let _ = child.kill();
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("Falha ao aguardar Git: {e}"))?;
    if !truncated && !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Git recusou a operação: {}",
            error.chars().take(1200).collect::<String>()
        ));
    }

    Ok(String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_OUTPUT)]).to_string())
}

pub fn inspect(workspace: &str, operation: &str, limit: usize) -> Result<Value, String> {
    let root = canonical_repo_root(workspace)?;
    let args = match operation {
        "status" => vec!["status", "--short", "--branch", "--untracked-files=normal"],
        "diff" => vec!["diff", "--no-ext-diff", "--no-color", "--stat", "--"],
        "diff_full" => vec!["diff", "--no-ext-diff", "--no-color", "--"],
        "diff_staged" => vec!["diff", "--cached", "--no-ext-diff", "--no-color", "--"],
        "branches" => vec!["branch", "--list", "--no-color"],
        "log" => {
            let n = limit.clamp(1, 30).to_string();
            let out = run_git(
                &root,
                &[
                    "log",
                    "--date=iso-strict",
                    "--pretty=format:%h%x09%ad%x09%an%x09%s",
                    "-n",
                    &n,
                ],
            )?;
            return Ok(
                json!({"success":true,"root":root.to_string_lossy(),"operation":"log","commits":out,"truncated":out.len() >= MAX_OUTPUT}),
            );
        }
        _ => return Err(
            "Operação Git desconhecida. Use status, diff, diff_full, diff_staged, log ou branches."
                .into(),
        ),
    };
    let out = run_git(&root, &args)?;
    Ok(
        json!({"success":true,"root":root.to_string_lossy(),"operation":operation,"output":out,"truncated":out.len() >= MAX_OUTPUT}),
    )
}

/// Sincroniza metadados recentes do Git com o SQLite. Nenhum conteúdo de arquivo é copiado.
pub fn sync_history(workspace: &str, limit: usize) -> Result<Value, String> {
    let root = canonical_repo_root(workspace)?;
    let head = run_git(&root, &["rev-parse", "HEAD"])?;
    let head = head.trim().to_string();
    let branch = run_git(&root, &["branch", "--show-current"])?;
    let branch = if branch.trim().is_empty() {
        "(detached HEAD)".to_string()
    } else {
        branch.trim().to_string()
    };
    let n = limit.clamp(1, 100).to_string();
    let raw = run_git(
        &root,
        &[
            "log",
            "--date=iso-strict",
            "--format=%H%x1f%h%x1f%an%x1f%aI%x1f%s",
            "-n",
            &n,
        ],
    )?;

    let mut commits = Vec::new();
    for line in raw.lines().filter(|line| !line.trim().is_empty()) {
        let fields: Vec<&str> = line.splitn(5, '\x1f').collect();
        if fields.len() != 5
            || !(fields[0].len() == 40 || fields[0].len() == 64)
            || !fields[0].bytes().all(|b| b.is_ascii_hexdigit())
        {
            continue;
        }
        let files_raw = run_git(
            &root,
            &[
                "diff-tree",
                "--root",
                "-m",
                "--no-commit-id",
                "--no-renames",
                "--name-only",
                "-r",
                "-z",
                fields[0],
            ],
        )?;
        let files = files_raw
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_string)
            .collect();
        commits.push(GitCommitRecord {
            hash: fields[0].to_string(),
            short_hash: fields[1].to_string(),
            author: fields[2].to_string(),
            authored_at: fields[3].to_string(),
            subject: fields[4].to_string(),
            files,
        });
    }

    let saved = git_history::store_git_history(&root.to_string_lossy(), &branch, &head, &commits)
        .map_err(|e| format!("Não foi possível salvar a memória Git no SQLite: {e}"))?;

    Ok(json!({
        "success": true,
        "operation": "sync_history",
        "root": root.to_string_lossy(),
        "branch": branch,
        "head": head,
        "commits_synced": saved,
        "files_linked": commits.iter().map(|commit| commit.files.len()).sum::<usize>(),
        "message": "Histórico Git sincronizado com a memória SQLite. Nenhum arquivo do projeto foi modificado."
    }))
}

pub fn search_history(workspace: &str, query: &str, limit: usize) -> Result<Value, String> {
    let root = canonical_repo_root(workspace)?;
    let commits = git_history::search_git_history(&root.to_string_lossy(), query, limit)
        .map_err(|e| format!("Não foi possível consultar a memória Git no SQLite: {e}"))?;
    Ok(json!({
        "success": true,
        "operation": "history_search",
        "root": root.to_string_lossy(),
        "query": query,
        "count": commits.len(),
        "commits": commits
    }))
}

pub async fn search_history_async(
    workspace: String,
    query: String,
    limit: usize,
) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || search_history(&workspace, &query, limit))
        .await
        .map_err(|e| format!("Falha na pesquisa da memória Git: {e}"))?
}

pub async fn sync_history_async(workspace: String, limit: usize) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || sync_history(&workspace, limit))
        .await
        .map_err(|e| format!("Falha na sincronização Git: {e}"))?
}

pub async fn inspect_async(
    workspace: String,
    operation: String,
    limit: usize,
) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || inspect(&workspace, &operation, limit))
        .await
        .map_err(|e| format!("Falha na tarefa Git: {e}"))?
}
