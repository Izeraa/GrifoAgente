CC ?= cc
AR ?= ar
CFLAGS ?= -std=c11 -Wall -Wextra -Wpedantic -Werror -O2
CPPFLAGS ?= -Iinclude
BUILD_DIR := build
LIB := $(BUILD_DIR)/libgrifosandbox.a
TEST_BIN := $(BUILD_DIR)/test_core
CORE_SRC := src/core/runtime.c
CORE_OBJ := $(BUILD_DIR)/runtime.o

.PHONY: all clean test

all: $(LIB)

$(BUILD_DIR):
	mkdir -p $@

$(CORE_OBJ): $(CORE_SRC) include/grifo_sandbox/core.h | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c $< -o $@

$(LIB): $(CORE_OBJ)
	$(AR) rcs $@ $^

$(TEST_BIN): tests/test_core.c $(LIB) | $(BUILD_DIR)
	$(CC) $(CPPFLAGS) $(CFLAGS) $< $(LIB) -o $@

test: $(TEST_BIN)
	./$(TEST_BIN)

clean:
	rm -rf $(BUILD_DIR)
