#pragma once

#include "gork_engine.h"

#include <string>

namespace gork {

class EngineLoader {
public:
    bool load(std::string* error);
    const GorkEngineVTable* vtable() const { return vtable_; }
    GorkEngine* engine() const { return engine_; }
    void* symbol(const char* name) const;
    void unload();

private:
    void* module_ = nullptr;
    const GorkEngineVTable* vtable_ = nullptr;
    GorkEngine* engine_ = nullptr;
};

}  // namespace gork
