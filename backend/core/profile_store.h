#pragma once

#include "settings.h"

#include <cstdint>
#include <string>
#include <vector>

namespace gork {

struct HistoryEntry {
    std::string url;
    std::string title;
    int64_t visited_unix_ms = 0;
};

struct Bookmark {
    std::string url;
    std::string title;
};

struct Profile {
    int64_t id = 1;
    std::string name = "Default";
    std::string data_dir;
    BrowserSettings settings;
    std::vector<HistoryEntry> history;
    std::vector<Bookmark> bookmarks;
};

class ProfileStore {
public:
    explicit ProfileStore(std::string user_data_dir);

    Profile& default_profile();
    const Profile& default_profile() const;
    void record_visit(const std::string& url, const std::string& title);
    void add_bookmark(const std::string& url, const std::string& title);
    const std::string& user_data_dir() const { return user_data_dir_; }

private:
    std::string user_data_dir_;
    Profile profile_;
};

}  // namespace gork
