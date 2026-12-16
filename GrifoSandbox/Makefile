CC ?= cc
AR ?= ar
CFLAGS ?= -std=c11 -Wall -Wextra -Wpedantic -Werror -O2
CPPFLAGS ?= -Iinclude
BUILD_DIR := build
LIB := $(BUILD_DIR)/libgrifosandbox.a
TEST_CORE := $(BUILD_DIR)/test_core
TEST_PROCESS := $(BUILD_DIR)/test_process
TEST_PROCFS_HELPER := $(BUILD_DIR)/test_procfs_helper
TEST_RESOURCE := $(BUILD_DIR)/test_resource
TEST_NAMESPACE := $(BUILD_DIR)/test_namespace
TEST_USER_NAMESPACE := $(BUILD_DIR)/test_user_namespace
TEST_USER_NAMESPACE_INTEGRATION := $(BUILD_DIR)/test_user_namespace_integration
TEST_FILESYSTEM := $(BUILD_DIR)/test_filesystem
TEST_PID_MANAGER := $(BUILD_DIR)/test_pid_manager
TEST_DEPENDENCY := $(BUILD_DIR)/test_dependency
TEST_DEPENDENCY_FIXTURE := $(BUILD_DIR)/libgrifo_dependency_fixture.so
SOURCES := src/core/runtime.c src/runtime/process.c src/runtime/resource.c src/runtime/namespace.c src/runtime/user_namespace.c src/runtime/filesystem.c src/runtime/fd_manager.c src/runtime/security.c src/runtime/pid_manager.c src/runtime/dependency.c
OBJECTS := $(BUILD_DIR)/runtime.o $(BUILD_DIR)/process.o $(BUILD_DIR)/resource.o $(BUILD_DIR)/namespace.o $(BUILD_DIR)/user_namespace.o $(BUILD_DIR)/filesystem.o $(BUILD_DIR)/fd_manager.o $(BUILD_DIR)/security.o $(BUILD_DIR)/pid_manager.o $(BUILD_DIR)/dependency.o

.PHONY: all clean test

all: $(LIB)

$(BUILD_DIR):
	mkdir -p $@

$(BUILD_DIR)/runtime.o: src/core/runtime.c include/grifo_sandbox/core.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/process.o: src/runtime/process.c src/runtime/fd_manager.c include/grifo_sandbox/fd_manager.h include/grifo_sandbox/process.h include/grifo_sandbox/resource.h include/grifo_sandbox/namespace.h include/grifo_sandbox/user_namespace.h include/grifo_sandbox/security.h include/grifo_sandbox/pid_manager.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/fd_manager.o: src/runtime/fd_manager.c include/grifo_sandbox/fd_manager.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/security.o: src/runtime/security.c include/grifo_sandbox/security.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/resource.o: src/runtime/resource.c include/grifo_sandbox/resource.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/namespace.o: src/runtime/namespace.c include/grifo_sandbox/namespace.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/user_namespace.o: src/runtime/user_namespace.c include/grifo_sandbox/user_namespace.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/filesystem.o: src/runtime/filesystem.c include/grifo_sandbox/filesystem.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/pid_manager.o: src/runtime/pid_manager.c include/grifo_sandbox/pid_manager.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/dependency.o: src/runtime/dependency.c include/grifo_sandbox/dependency.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(LIB): $(OBJECTS)
	$(AR) rcs $@ $^

$(TEST_CORE): tests/test_core.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_PROCESS): tests/test_process.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_PROCFS_HELPER): tests/test_procfs_helper.c | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -static $< -o $@

$(TEST_RESOURCE): tests/test_resource.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_NAMESPACE): tests/test_namespace.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_USER_NAMESPACE): tests/test_user_namespace.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_USER_NAMESPACE_INTEGRATION): tests/test_user_namespace_integration.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_FILESYSTEM): tests/test_filesystem.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_PID_MANAGER): tests/test_pid_manager.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_DEPENDENCY_FIXTURE): tests/dependency_fixture.c | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -fPIC -shared $< -Wl,-soname,libgrifo_dependency_fixture.so -o $@

$(TEST_DEPENDENCY): tests/test_dependency.c $(LIB) $(TEST_DEPENDENCY_FIXTURE) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(TEST_DEPENDENCY_FIXTURE) $(LIB) -Wl,-rpath,'$ORIGIN' -lsqlite3 -o $@

test: $(TEST_CORE) $(TEST_PROCESS) $(TEST_PROCFS_HELPER) $(TEST_RESOURCE) $(TEST_NAMESPACE) $(TEST_USER_NAMESPACE) $(TEST_USER_NAMESPACE_INTEGRATION) $(TEST_FILESYSTEM) $(TEST_PID_MANAGER) $(TEST_DEPENDENCY)
	./$(TEST_CORE)
	./$(TEST_PROCESS) ./$(TEST_PROCFS_HELPER)
	./$(TEST_RESOURCE)
	./$(TEST_NAMESPACE)
	./$(TEST_USER_NAMESPACE)
	./$(TEST_USER_NAMESPACE_INTEGRATION)
	./$(TEST_FILESYSTEM)
	./$(TEST_PID_MANAGER)
	./$(TEST_DEPENDENCY)

clean:
	rm -rf $(BUILD_DIR)
