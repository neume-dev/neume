LIBDAISY_DIR ?= libDaisy
BUILD_DIR = build
SYSTEM_FILES_DIR = $(LIBDAISY_DIR)/core
CPP_STANDARD = -std=gnu++17

ifeq ($(MODE),score)
TARGET = neume_seed_score
CPP_SOURCES = seed_score.cpp
C_INCLUDES += -I../../../crates/neume-sdk/include -I$(SCORE_INCLUDE)
else
TARGET = neume_seed_midi
CPP_SOURCES = seed_midi.cpp
endif

include $(SYSTEM_FILES_DIR)/Makefile
