#include "gork_backend.h"

#include <iostream>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

int g_fails = 0;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-split-view-hwnd-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0,
        L"STATIC",
        L"gork-split-parent",
        WS_OVERLAPPED | WS_CLIPCHILDREN | WS_VISIBLE,
        0,
        0,
        640,
        480,
        nullptr,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
    expect(parent != nullptr, "parent window creates");
    if (parent)
        ShowWindow(parent, SW_SHOW);
#endif

    GorkHwnd left = gork_backend_create_view(backend, parent, "https://example.com/left", nullptr);
    GorkHwnd right = gork_backend_create_view(backend, parent, "https://example.com/right", nullptr);
    expect(left != nullptr, "left split view creates");
    expect(right != nullptr, "right split view creates");
    expect(left != right, "split panes use distinct view IDs");

    GorkViewRect left_rect { 8, 40, 300, 400 };
    GorkViewRect right_rect { 316, 40, 300, 400 };
    gork_backend_resize_view(backend, left, left_rect);
    gork_backend_resize_view(backend, right, right_rect);

    gork_backend_set_view_focused(backend, left, 1);
    gork_backend_set_view_focused(backend, right, 0);
    gork_backend_resize_view(backend, left, left_rect);
    gork_backend_resize_view(backend, right, right_rect);

    expect(!gork_backend_view_is_sleeping(backend, left), "left pane stays awake");
    expect(!gork_backend_view_is_sleeping(backend, right), "right pane stays awake after sibling focus");

#if defined(_WIN32)
    expect(IsWindow(left) != 0, "left pane HWND is alive");
    expect(IsWindow(right) != 0, "right pane HWND is alive");
    expect((GetWindowLongW(left, GWL_STYLE) & WS_VISIBLE) != 0, "left pane stays visible");
    expect((GetWindowLongW(right, GWL_STYLE) & WS_VISIBLE) != 0,
           "right pane stays visible when left is focused");

    RECT left_box {};
    RECT right_box {};
    expect(GetWindowRect(left, &left_box) != 0, "left pane rect reads");
    expect(GetWindowRect(right, &right_box) != 0, "right pane rect reads");
    expect((left_box.right - left_box.left) > 0 && (left_box.bottom - left_box.top) > 0,
           "left pane has a positive rect");
    expect((right_box.right - right_box.left) > 0 && (right_box.bottom - right_box.top) > 0,
           "right pane has a positive rect");
    expect(left_box.right <= right_box.left, "split pane HWNDs do not overlap");

    gork_backend_set_view_focused(backend, right, 1);
    gork_backend_resize_view(backend, left, left_rect);
    gork_backend_resize_view(backend, right, right_rect);
    expect((GetWindowLongW(left, GWL_STYLE) & WS_VISIBLE) != 0,
           "focusing the right pane does not hide the left sibling");
    expect((GetWindowLongW(right, GWL_STYLE) & WS_VISIBLE) != 0, "right pane stays visible after focus");

    // Capture sequence: first tab stays loaded, second tab is created and shown,
    // then both panes are placed side-by-side and resized again.
    ShowWindow(left, SW_HIDE);
    GorkViewRect full { 8, 8, 600, 400 };
    gork_backend_resize_view(backend, right, full);
    ShowWindow(right, SW_SHOW);
    gork_backend_resize_view(backend, left, left_rect);
    gork_backend_resize_view(backend, right, right_rect);
    expect((GetWindowLongW(left, GWL_STYLE) & WS_VISIBLE) != 0,
           "left pane is shown after the split resize");
    expect((GetWindowLongW(right, GWL_STYLE) & WS_VISIBLE) != 0,
           "right pane stays shown after the split resize");
    RECT left_after {};
    RECT right_after {};
    GetWindowRect(left, &left_after);
    GetWindowRect(right, &right_after);
    expect((left_after.right - left_after.left) > 0 && (left_after.bottom - left_after.top) > 0,
           "left pane keeps a positive rect after the capture resize sequence");
    expect(left_after.right <= right_after.left, "resized split panes stay non-overlapping");
    expect(left != right, "split panes keep distinct HWNDs after resize");
#endif

    gork_backend_destroy_view(backend, left);
    gork_backend_destroy_view(backend, right);
    gork_backend_destroy(backend);
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif
    return g_fails == 0 ? 0 : 1;
}
