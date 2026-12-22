#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include "desktop.h"
#include <windows.h>

#include <shellapi.h>
#include <stdio.h>

#define TRAY (WM_APP + 1)
static NOTIFYICONDATAW tray;
static UINT explorer_restarted;

void native_error(const char *message) {
  MessageBoxA(NULL, message, "SonicDesk", MB_OK | MB_ICONERROR);
}

static void arm_idle(void) {
  KillTimer(tray.hWnd, 1);
  UINT ms = sd_idle_ms();
  if (ms)
    SetTimer(tray.hWnd, 1, ms, NULL);
}

// Out-of-context callbacks run on our message thread. Filter child controls,
// popups and tool windows without reading titles or opening other processes.
static void CALLBACK received(HWINEVENTHOOK hook, DWORD event, HWND window,
                              LONG object, LONG child, DWORD thread,
                              DWORD time) {
  (void)hook;
  (void)thread;
  (void)time;
  if (!window || object != OBJID_WINDOW || child != CHILDID_SELF ||
      GetAncestor(window, GA_ROOT) != window || GetWindow(window, GW_OWNER) ||
      window == GetShellWindow() || window == GetDesktopWindow() ||
      (GetWindowLongPtr(window, GWL_EXSTYLE) & WS_EX_TOOLWINDOW))
    return;
  sd_event(event == EVENT_SYSTEM_FOREGROUND ? "window_focused"
           : event == EVENT_OBJECT_SHOW     ? "window_opened"
                                            : "window_closed");
  arm_idle();
}

static void show_menu(HWND hwnd) {
  HMENU menu = CreatePopupMenu();
  if (!menu)
    return;
  wchar_t title[64];
  int volume = sd_volume();
  swprintf(title, 64, L"SonicDesk    %d%%", volume);
  AppendMenu(menu, MF_GRAYED, 0, title);
  AppendMenu(menu, MF_STRING, SD_TOGGLE,
             sd_enabled() ? L"&Mute" : L"&Enable sound");
  AppendMenu(menu, MF_SEPARATOR, 0, NULL);
  int levels[] = {10, 25, 50, 75, 100};
  for (size_t i = 0; i < ARRAYSIZE(levels); i++) {
    swprintf(title, 64, L"%d%%", levels[i]);
    AppendMenu(menu, levels[i] == volume ? MF_CHECKED : MF_STRING, levels[i],
               title);
  }
  AppendMenu(menu, MF_SEPARATOR, 0, NULL);
  AppendMenu(menu, sd_enabled() && volume ? MF_STRING : MF_GRAYED, SD_PREVIEW,
             L"&Preview");
  AppendMenu(menu, MF_STRING, SD_RELOAD, L"&Reload settings");
  AppendMenu(menu, MF_STRING, SD_REPORT, L"&Diagnostics...");
  AppendMenu(menu, MF_STRING, SD_QUIT, L"&Quit");
  POINT p;
  GetCursorPos(&p);
  SetForegroundWindow(hwnd);
  int action = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y,
                              0, hwnd, NULL);
  DestroyMenu(menu);
  PostMessage(hwnd, WM_NULL, 0, 0);
  if (action == SD_QUIT)
    PostQuitMessage(0);
  else if (action == SD_REPORT) {
    char report[2048];
    sd_report(report);
    MessageBoxA(hwnd, report, "SonicDesk diagnostics - Ctrl+C to copy",
                MB_OK | MB_ICONINFORMATION);
  } else if (action) {
    if (!sd_action(action))
      native_error("Action failed. Check Diagnostics and config.toml.");
    arm_idle();
  }
}

static LRESULT CALLBACK procedure(HWND hwnd, UINT msg, WPARAM w, LPARAM l) {
  if (explorer_restarted && msg == explorer_restarted) {
    Shell_NotifyIcon(NIM_ADD, &tray);
    return 0;
  }
  switch (msg) {
  case TRAY:
    if (l == WM_LBUTTONUP || l == WM_RBUTTONUP)
      show_menu(hwnd);
    return 0;
  case WM_TIMER:
    arm_idle();
    return 0;
  case WM_CLOSE:
    PostQuitMessage(0);
    return 0;
  default:
    return DefWindowProc(hwnd, msg, w, l);
  }
}

int native_run(void) {
  HINSTANCE instance = GetModuleHandle(NULL);
  WNDCLASSW wc = {0};
  wc.hInstance = instance;
  wc.lpszClassName = L"SonicDeskTray";
  wc.lpfnWndProc = procedure;
  if (!RegisterClass(&wc))
    return 1;
  tray.cbSize = sizeof(tray);
  tray.hWnd = CreateWindowEx(WS_EX_TOOLWINDOW, wc.lpszClassName, L"SonicDesk",
                             WS_POPUP, 0, 0, 0, 0, NULL, NULL, instance, NULL);
  if (!tray.hWnd)
    return 1;
  explorer_restarted = RegisterWindowMessage(L"TaskbarCreated");
  tray.uID = 1;
  tray.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
  tray.uCallbackMessage = TRAY;
  lstrcpy(tray.szTip, L"SonicDesk");
  SHSTOCKICONINFO stock = {0};
  stock.cbSize = sizeof(stock);
  SHGetStockIconInfo(SIID_AUDIOFILES, SHGSI_ICON | SHGSI_SMALLICON, &stock);
  tray.hIcon = stock.hIcon ? stock.hIcon : LoadIcon(NULL, IDI_APPLICATION);
  DWORD flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
  HWINEVENTHOOK focus =
      SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, NULL,
                      received, 0, 0, flags);
  HWINEVENTHOOK visibility = SetWinEventHook(
      EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE, NULL, received, 0, 0, flags);
  int result = 1;
  if (visibility && focus && Shell_NotifyIcon(NIM_ADD, &tray)) {
    MSG msg;
    int status;
    while ((status = GetMessage(&msg, NULL, 0, 0)) > 0) {
      TranslateMessage(&msg);
      DispatchMessage(&msg);
    }
    result = status < 0;
    Shell_NotifyIcon(NIM_DELETE, &tray);
  }
  if (focus)
    UnhookWinEvent(focus);
  if (visibility)
    UnhookWinEvent(visibility);
  if (stock.hIcon)
    DestroyIcon(stock.hIcon);
  DestroyWindow(tray.hWnd);
  return result;
}
