#pragma once

#include <string>

namespace gork {

// Writes a local minidump. Never uploads. When qa_mode is true, no modal
// MessageBox is shown.
bool write_minidump(const std::string& dump_dir, bool qa_mode, std::string* error);

}  // namespace gork
