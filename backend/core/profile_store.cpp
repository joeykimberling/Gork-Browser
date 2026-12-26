#include "profile_store.h"

#include <chrono>

namespace gork {

ProfileStore::ProfileStore(std::string user_data_dir)
    : user_data_dir_(std::move(user_data_dir))
{
    profile_.data_dir = user_data_dir_;
}

Profile& ProfileStore::default_profile()
{
    return profile_;
}

const Profile& ProfileStore::default_profile() const
{
    return profile_;
}

void ProfileStore::record_visit(const std::string& url, const std::string& title)
{
    HistoryEntry entry;
    entry.url = url;
    entry.title = title;
    entry.visited_unix_ms = std::chrono::duration_cast<std::chrono::milliseconds>(
        std::chrono::system_clock::now().time_since_epoch())
                                .count();
    profile_.history.push_back(std::move(entry));
}

void ProfileStore::add_bookmark(const std::string& url, const std::string& title)
{
    profile_.bookmarks.push_back(Bookmark { url, title });
}

}  // namespace gork
