CXX      ?= g++
MOC      ?= /usr/lib/qt6/moc
PKGCFG   ?= pkg-config

QT_CFLAGS := $(shell $(PKGCFG) --cflags Qt6Core Qt6Qml)
QT_LIBS   := $(shell $(PKGCFG) --libs Qt6Core Qt6Qml)

RUST_LIB := ../target/release/libmomo_ffi.a
TARGET   := libmomoqml.so

CXXFLAGS := -O2 -fPIC -std=c++17 -Wall -Wextra $(QT_CFLAGS)
LDFLAGS  := -shared -Wl,--exclude-libs,ALL $(QT_LIBS) $(RUST_LIB) -lpthread -ldl -lm

MOC_SRCS := moc_momo_monitor.cpp moc_momo_plugin.cpp
OBJS     := momo_monitor.o momo_plugin.o moc_momo_monitor.o moc_momo_plugin.o

.PHONY: all clean

all: $(TARGET)

moc_momo_monitor.cpp: momo_monitor.h
	$(MOC) $< -o $@

moc_momo_plugin.cpp: momo_plugin.h
	$(MOC) $< -o $@

%.o: %.cpp momo_ffi.h momo_monitor.h momo_plugin.h
	$(CXX) $(CXXFLAGS) -c $< -o $@

$(TARGET): $(OBJS) $(RUST_LIB)
	$(CXX) -o $@ $(OBJS) $(LDFLAGS)

clean:
	rm -f $(TARGET) $(OBJS) $(MOC_SRCS)
