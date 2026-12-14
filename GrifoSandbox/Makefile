CC ?= cc
AR ?= ar
CFLAGS ?= -std=c11 -Wall -Wextra -Wpedantic -Werror -O2
CPPFLAGS ?= -Iinclude
BUILD_DIR := build
LIB := $(BUILD_DIR)/libgrifosandbox.a
TEST_CORE := $(BUILD_DIR)/test_core
TEST_PROCESS := $(BUILD_DIR)/test_process
SOURCES := src/core/runtime.c src/runtime/process.c
OBJECTS := $(BUILD_DIR)/runtime.o $(BUILD_DIR)/process.o

.PHONY: all clean test

all: $(LIB)

$(BUILD_DIR):
	mkdir -p $@

$(BUILD_DIR)/runtime.o: src/core/runtime.c include/grifo_sandbox/core.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(BUILD_DIR)/process.o: src/runtime/process.c include/grifo_sandbox/process.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(LIB): $(OBJECTS)
	$(AR) rcs $@ $^

$(TEST_CORE): tests/test_core.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

$(TEST_PROCESS): tests/test_process.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

test: $(TEST_CORE) $(TEST_PROCESS)
	./$(TEST_CORE)
	./$(TEST_PROCESS)

clean:
	rm -rf $(BUILD_DIR)
