#pragma once

#include "gork_engine.h"

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>

inline constexpr wchar_t kGorkPaneHostClass[] = L"GorkPaneHost";

inline LRESULT CALLBACK GorkPaneHostProc(HWND hwnd, UINT msg, WPARAM wparam, LPARAM lparam)
{
    switch (msg) {
    case WM_ERASEBKGND:
        return 1;
    case WM_SIZE: {
        HWND child = GetWindow(hwnd, GW_CHILD);
        if (child) {
            RECT client {};
            GetClientRect(hwnd, &client);
            SetWindowPos(
                child,
                nullptr,
                0,
                0,
                client.right,
                client.bottom,
                SWP_NOZORDER | SWP_SHOWWINDOW);
        }
        return 0;
    }
    default:
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
}

inline void gork_register_pane_host_class()
{
    static bool registered = false;
    if (registered)
        return;
    WNDCLASSW wc {};
    wc.lpfnWndProc = GorkPaneHostProc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = kGorkPaneHostClass;
    wc.hbrBackground = nullptr;
    wc.style = CS_HREDRAW | CS_VREDRAW;
    RegisterClassW(&wc);
    registered = true;
}

inline void gork_apply_clip_styles(HWND hwnd)
{
    if (!hwnd || !IsWindow(hwnd))
        return;
    LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    style |= WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
    SetWindowLongPtrW(hwnd, GWL_STYLE, style);
    SetWindowPos(
        hwnd,
        nullptr,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
}

inline HWND gork_create_pane_host(HWND parent)
{
    gork_register_pane_host_class();
    const DWORD style = parent ? (WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS)
                               : (WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS);
    int width = 640;
    int height = 480;
    if (parent) {
        RECT parent_client {};
        if (GetClientRect(parent, &parent_client) && parent_client.right > 0
            && parent_client.bottom > 0) {
            width = parent_client.right;
            height = parent_client.bottom;
        }
    }
    HWND host = CreateWindowExW(
        0,
        kGorkPaneHostClass,
        L"GorkPaneHost",
        style,
        0,
        0,
        width,
        height,
        parent,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
    if (host) {
        gork_apply_clip_styles(host);
        ShowWindow(host, SW_SHOW);
    }
    return host;
}

inline void gork_fill_host(HWND host, HWND child)
{
    if (!host || !child)
        return;
    RECT client {};
    GetClientRect(host, &client);
    SetWindowPos(
        child,
        nullptr,
        0,
        0,
        client.right > 0 ? client.right : 1,
        client.bottom > 0 ? client.bottom : 1,
        SWP_NOZORDER | SWP_SHOWWINDOW);
    gork_apply_clip_styles(child);
}

inline void gork_resize_pane_host(HWND host, HWND child, const GorkViewRect& rect)
{
    if (!host)
        return;
    SetWindowRgn(host, nullptr, TRUE);
    SetWindowPos(
        host,
        nullptr,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    ShowWindow(host, SW_SHOW);
    if (child) {
        SetWindowRgn(child, nullptr, TRUE);
        gork_fill_host(host, child);
        SendMessageW(child, WM_SIZE, 0, MAKELPARAM(rect.width, rect.height));
        InvalidateRect(child, nullptr, TRUE);
        UpdateWindow(child);
        RedrawWindow(
            child,
            nullptr,
            nullptr,
            RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME | RDW_ALLCHILDREN);
        SetWindowRgn(child, nullptr, TRUE);
    }
    InvalidateRect(host, nullptr, TRUE);
    UpdateWindow(host);
    RedrawWindow(
        host,
        nullptr,
        nullptr,
        RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME | RDW_ALLCHILDREN);
}

inline void gork_present_pane_host(HWND host, HWND child)
{
    if (host && IsWindow(host)) {
        SetWindowRgn(host, nullptr, TRUE);
        ShowWindow(host, SW_SHOW);
        InvalidateRect(host, nullptr, TRUE);
        UpdateWindow(host);
        RedrawWindow(host, nullptr, nullptr, RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN);
    }
    if (child && IsWindow(child)) {
        SetWindowRgn(child, nullptr, TRUE);
        ShowWindow(child, SW_SHOW);
        RECT client {};
        GetClientRect(child, &client);
        SendMessageW(child, WM_SIZE, 0, MAKELPARAM(client.right, client.bottom));
        InvalidateRect(child, nullptr, TRUE);
        UpdateWindow(child);
        RedrawWindow(child, nullptr, nullptr, RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN);
    }
}
#endif
