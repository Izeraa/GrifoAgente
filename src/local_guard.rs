//! Guarda do servidor local contra DNS rebinding e requisições entre sites.
//!
//! O Grifo escuta apenas em `127.0.0.1`, mas isso não impede que uma página aberta no
//! navegador alcance a API: com DNS rebinding, um domínio do atacante passa a resolver para
//! `127.0.0.1` e o navegador envia as requisições com `Host: dominio-do-atacante`. Como a API
//! lê e escreve arquivos na pasta autorizada, toda requisição precisa provar que foi
//! endereçada ao próprio loopback:
//!
//! - o cabeçalho `Host`, quando presente, precisa ser `127.0.0.1`, `localhost` ou `::1`;
//! - o cabeçalho `Origin`, quando presente (o navegador o envia em POST/PUT/DELETE e em
//!   requisições entre origens), também precisa apontar para o loopback. `Origin: null`
//!   (iframes sandbox, arquivos locais) é recusado.
//!
//! Clientes que não são navegadores (curl, scripts, a própria IA) normalmente não enviam
//! `Origin` e continuam funcionando.

use axum::{
    extract::Request,
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

/// Extrai o nome do host de um valor `host[:porta]` ou `[ipv6][:porta]`.
fn host_name(authority: &str) -> &str {
    let authority = authority.trim();
    if let Some(rest) = authority.strip_prefix('[') {
        // IPv6 entre colchetes: "[::1]:3000"
        return rest.split(']').next().unwrap_or("");
    }
    authority.split(':').next().unwrap_or("")
}

/// `true` quando o nome de host é exatamente um endereço de loopback aceito.
fn is_loopback_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    )
}

/// Valida o cabeçalho `Host` (`127.0.0.1:3000`, `localhost:3000`, `[::1]:3000`).
pub fn is_loopback_host(host: &str) -> bool {
    is_loopback_name(host_name(host))
}

/// Valida o cabeçalho `Origin` (`http://127.0.0.1:3000`). `null` e esquemas que não
/// sejam http/https são recusados.
pub fn is_loopback_origin(origin: &str) -> bool {
    let origin = origin.trim();
    let authority = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"));
    match authority {
        Some(authority) => {
            // Origin não tem caminho; qualquer "/" ou "@" indica valor malformado.
            !authority.contains(['/', '@', '\\']) && is_loopback_host(authority)
        }
        None => false,
    }
}

fn forbidden(message: &str) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({ "success": false, "error": message })),
    )
        .into_response()
}

/// Middleware axum: recusa requisições cujo `Host` ou `Origin` não seja o loopback.
pub async fn require_loopback(request: Request, next: Next) -> Response {
    let headers = request.headers();

    if let Some(host) = headers.get(header::HOST) {
        match host.to_str() {
            Ok(host) if is_loopback_host(host) => {}
            _ => return forbidden("Host não permitido: o Grifo só atende o endereço local."),
        }
    }

    if let Some(origin) = headers.get(header::ORIGIN) {
        match origin.to_str() {
            Ok(origin) if is_loopback_origin(origin) => {}
            _ => return forbidden("Origem não permitida: requisição de outro site recusada."),
        }
    }

    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{middleware, routing::get, Router};

    #[test]
    fn accepts_loopback_hosts() {
        for host in [
            "127.0.0.1",
            "127.0.0.1:3000",
            "localhost",
            "LocalHost:3000",
            "[::1]:3000",
            "[::1]",
        ] {
            assert!(is_loopback_host(host), "deveria aceitar {host}");
        }
    }

    #[test]
    fn rejects_foreign_and_lookalike_hosts() {
        for host in [
            "evil.example",
            "evil.example:3000",
            "localhost.evil.example",
            "127.0.0.1.evil.example",
            "127.0.0.2:3000",
            "0.0.0.0:3000",
            "",
            "[::2]:3000",
        ] {
            assert!(!is_loopback_host(host), "deveria recusar {host:?}");
        }
    }

    #[test]
    fn origin_must_be_http_loopback_without_tricks() {
        assert!(is_loopback_origin("http://127.0.0.1:3000"));
        assert!(is_loopback_origin("http://localhost:3000"));
        assert!(is_loopback_origin("http://[::1]:3000"));
        for origin in [
            "null",
            "",
            "https://evil.example",
            "http://localhost.evil.example",
            "http://evil.example@127.0.0.1:3000",
            "http://127.0.0.1:3000/caminho",
            "file://localhost",
            "http://evil.example\\@127.0.0.1",
        ] {
            assert!(!is_loopback_origin(origin), "deveria recusar {origin:?}");
        }
    }

    /// Sobe um servidor real e envia cabeçalhos reais (inclusive `Host` forjado).
    #[tokio::test]
    async fn middleware_blocks_rebinding_and_cross_site_requests() {
        let app = Router::new()
            .route("/ping", get(|| async { "ok" }))
            .layer(middleware::from_fn(require_loopback));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{port}/ping");

        let ok = client.get(&url).send().await.unwrap();
        assert_eq!(ok.status(), 200, "requisição normal precisa passar");

        let same_origin = client
            .get(&url)
            .header("Origin", format!("http://127.0.0.1:{port}"))
            .send()
            .await
            .unwrap();
        assert_eq!(same_origin.status(), 200, "mesma origem precisa passar");

        let rebinding = client
            .get(&url)
            .header("Host", "evil.example")
            .send()
            .await
            .unwrap();
        assert_eq!(
            rebinding.status(),
            403,
            "Host forjado precisa ser bloqueado"
        );

        let cross_site = client
            .get(&url)
            .header("Origin", "https://evil.example")
            .send()
            .await
            .unwrap();
        assert_eq!(
            cross_site.status(),
            403,
            "Origin externo precisa ser bloqueado"
        );

        let null_origin = client
            .get(&url)
            .header("Origin", "null")
            .send()
            .await
            .unwrap();
        assert_eq!(
            null_origin.status(),
            403,
            "Origin null precisa ser bloqueado"
        );
    }
}
