#import "desktop.h"
#import <AppKit/AppKit.h>

void native_error(const char *message) {
  @autoreleasepool {
    [NSApplication sharedApplication];
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"SonicDesk";
    alert.informativeText = [NSString stringWithUTF8String:message];
    [alert runModal];
  }
}

@interface Controller : NSObject <NSApplicationDelegate, NSMenuDelegate>
@property(strong) NSStatusItem *status;
@property(strong) NSTimer *idle;
@end

@implementation Controller
- (void)armIdle {
  [self.idle invalidate];
  uint32_t delay = sd_idle_ms();
  if (delay) {
    self.idle = [NSTimer scheduledTimerWithTimeInterval:delay / 1000.0
                                                 target:self
                                               selector:@selector(expired:)
                                               userInfo:nil
                                                repeats:NO];
  }
}
- (void)expired:(NSTimer *)sender {
  [self armIdle];
}
- (void)event:(NSNotification *)notification {
  NSRunningApplication *app = notification.userInfo[NSWorkspaceApplicationKey];
  if ([notification.name isEqual:NSWorkspaceActiveSpaceDidChangeNotification]) {
    sd_event("workspace_changed");
  } else {
    if (!app || app.activationPolicy != NSApplicationActivationPolicyRegular)
      return;
    if ([notification.name isEqual:NSWorkspaceDidLaunchApplicationNotification])
      sd_event("window_opened");
    else if ([notification.name
                 isEqual:NSWorkspaceDidTerminateApplicationNotification])
      sd_event("window_closed");
    else
      sd_event("window_focused");
  }
  [self armIdle];
}
- (void)updateIcon {
  self.status.button.image =
      [NSImage imageWithSystemSymbolName:sd_enabled() ? @"speaker.wave.2"
                                                      : @"speaker.slash"
                accessibilityDescription:@"SonicDesk"];
  self.status.button.toolTip = @"SonicDesk";
}
- (void)applicationDidFinishLaunching:(NSNotification *)notification {
  self.status = [[NSStatusBar systemStatusBar]
      statusItemWithLength:NSSquareStatusItemLength];
  [self updateIcon];
  NSMenu *menu = [NSMenu new];
  menu.autoenablesItems = NO;
  menu.delegate = self;
  self.status.menu = menu;
  NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
  for (NSString *name in @[
         NSWorkspaceDidLaunchApplicationNotification,
         NSWorkspaceDidTerminateApplicationNotification,
         NSWorkspaceDidActivateApplicationNotification,
         NSWorkspaceActiveSpaceDidChangeNotification
       ]) {
    [center addObserver:self selector:@selector(event:) name:name object:nil];
  }
}
- (NSMenuItem *)add:(NSString *)title tag:(NSInteger)tag menu:(NSMenu *)menu {
  NSMenuItem *item = [menu addItemWithTitle:title
                                     action:@selector(selectItem:)
                              keyEquivalent:@""];
  item.target = self;
  item.tag = tag;
  return item;
}
- (void)menuNeedsUpdate:(NSMenu *)menu {
  [menu removeAllItems];
  int volume = sd_volume();
  [self add:[NSString stringWithFormat:@"SonicDesk     %d%%", volume]
        tag:0
       menu:menu]
      .enabled = NO;
  [self add:sd_enabled() ? @"Mute" : @"Enable sound" tag:SD_TOGGLE menu:menu];
  [menu addItem:NSMenuItem.separatorItem];
  for (NSNumber *level in @[ @10, @25, @50, @75, @100 ]) {
    NSMenuItem *item = [self add:[NSString stringWithFormat:@"%@%%", level]
                             tag:level.integerValue
                            menu:menu];
    if (volume == level.intValue)
      item.state = NSControlStateValueOn;
  }
  [menu addItem:NSMenuItem.separatorItem];
  [self add:@"Preview" tag:SD_PREVIEW menu:menu].enabled =
      sd_enabled() && volume;
  [self add:@"Reload settings" tag:SD_RELOAD menu:menu];
  [self add:@"Diagnostics…" tag:SD_REPORT menu:menu];
  [self add:@"Quit SonicDesk" tag:SD_QUIT menu:menu].keyEquivalent = @"q";
}
- (void)selectItem:(NSMenuItem *)item {
  if (item.tag == SD_QUIT) {
    [NSApp terminate:nil];
  } else if (item.tag == SD_REPORT) {
    char report[2048];
    sd_report(report);
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"SonicDesk diagnostics";
    alert.informativeText = [NSString stringWithUTF8String:report];
    [alert addButtonWithTitle:@"Done"];
    [alert addButtonWithTitle:@"Copy report"];
    if ([alert runModal] == NSAlertSecondButtonReturn) {
      NSPasteboard *board = NSPasteboard.generalPasteboard;
      [board clearContents];
      [board setString:alert.informativeText forType:NSPasteboardTypeString];
    }
  } else {
    if (!sd_action((int)item.tag))
      native_error("Action failed. Check Diagnostics and config.toml.");
    [self updateIcon];
    [self armIdle];
  }
}
@end

int native_run(void) {
  @autoreleasepool {
    NSApplication *app = [NSApplication sharedApplication];
    [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
    __attribute__((objc_precise_lifetime)) Controller *controller =
        [Controller new];
    app.delegate = controller;
    [app run];
  }
  return 0;
}
