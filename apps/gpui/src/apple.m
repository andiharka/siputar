#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <AVKit/AVKit.h>
#import <math.h>

// Read the system animation preference without modifying any settings.
bool siputar_reduce_motion(void) {
    return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
}

// The app has no native Edit menu, so route Cmd+V within the key prompt.
// AppKit still owns the masked editor. Only a deliberate shortcut/button reads
// plain text, and nothing is sent to the operating system clipboard.
@interface SIPUTARKeyAccessory : NSView
@property(nonatomic, readonly) NSSecureTextField *keyField;
@property(nonatomic, readonly) NSButton *pasteButton;
- (instancetype)initWithIndonesian:(BOOL)idLocale
                         capacity:(size_t)capacity
                   testPasteboard:(NSPasteboard *)testPasteboard;
- (void)pasteKey:(id)sender;
- (void)clearKey;
@end

@implementation SIPUTARKeyAccessory {
    size_t _capacity;
    NSPasteboard *_testPasteboard;
}

- (instancetype)initWithIndonesian:(BOOL)idLocale
                         capacity:(size_t)capacity
                   testPasteboard:(NSPasteboard *)testPasteboard {
    self = [super initWithFrame:NSMakeRect(0, 0, 382, 34)];
    if (!self) return nil;
    _capacity = capacity;
    _testPasteboard = testPasteboard;
    _keyField = [[NSSecureTextField alloc] initWithFrame:NSMakeRect(0, 5, 278, 24)];
    _keyField.placeholderString = idLocale ? @"Kunci API" : @"API key";
    _keyField.accessibilityLabel = _keyField.placeholderString;
    _pasteButton = [NSButton buttonWithTitle:(idLocale ? @"Tempel" : @"Paste")
                                      target:self
                                      action:@selector(pasteKey:)];
    _pasteButton.frame = NSMakeRect(288, 0, 94, 34);
    [self addSubview:_keyField];
    [self addSubview:_pasteButton];
    _keyField.nextKeyView = _pasteButton;
    return self;
}

- (BOOL)performKeyEquivalent:(NSEvent *)event {
    const NSEventModifierFlags mask = NSEventModifierFlagCommand | NSEventModifierFlagControl
        | NSEventModifierFlagOption | NSEventModifierFlagShift;
    NSResponder *responder = self.window.firstResponder;
    BOOL editingKey = responder && (responder == self.keyField || responder == self.keyField.currentEditor);
    if (editingKey && event.type == NSEventTypeKeyDown
        && (event.modifierFlags & mask) == NSEventModifierFlagCommand
        && [event.charactersIgnoringModifiers.lowercaseString isEqualToString:@"v"]) {
        [self pasteKey:nil];
        return YES;
    }
    return [super performKeyEquivalent:event];
}

- (void)pasteKey:(id)sender {
    (void)sender;
    NSPasteboard *board = _testPasteboard ?: NSPasteboard.generalPasteboard;
    NSString *value = [[board stringForType:NSPasteboardTypeString]
        stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    if (!value.length || [value lengthOfBytesUsingEncoding:NSUTF8StringEncoding] > _capacity) {
        NSBeep();
        return;
    }
    // Replace the whole key rather than appending to an earlier attempt.
    // End the prior edit so its field editor can't overwrite the new value.
    [self.keyField abortEditing];
    self.keyField.stringValue = value;
    [self.window makeFirstResponder:self.keyField];
    NSText *editor = self.keyField.currentEditor;
    if (editor) editor.selectedRange = NSMakeRange(value.length, 0);
}

- (void)clearKey {
    NSText *editor = self.keyField.currentEditor;
    if (editor) editor.string = @"";
    [self.keyField abortEditing];
    self.keyField.stringValue = @"";
}
@end

// Only this dialog and the caller see the key. Never start a shell or put
// credentials into argv. The caller persists a validated key in Keychain.
int siputar_prompt_api_key(unsigned char *storage, size_t capacity, bool idLocale) {
    if (![NSThread isMainThread] || !storage || capacity < 1) return 0;
    @autoreleasepool {
        NSAlert *prompt = [NSAlert new];
        prompt.messageText = idLocale ? @"Kunci API ElevenLabs" : @"ElevenLabs API key";
        prompt.informativeText = idLocale
            ? @"Ketik atau tempel kunci. Kunci disimpan di Rantai Kunci macOS, dan tidak ada audio yang dibuat sekarang."
            : @"Type or paste the key. It is stored in macOS Keychain. This does not generate audio.";
        SIPUTARKeyAccessory *accessory = [[SIPUTARKeyAccessory alloc]
            initWithIndonesian:idLocale capacity:capacity testPasteboard:nil];
        [prompt addButtonWithTitle:(idLocale ? @"Simpan ke Rantai Kunci" : @"Save to Keychain")];
        [prompt addButtonWithTitle:(idLocale ? @"Batal" : @"Cancel")];
        prompt.accessoryView = accessory;
        prompt.window.initialFirstResponder = accessory.keyField;
        NSModalResponse result = [prompt runModal];
        [accessory.keyField validateEditing];
        NSData *bytes = result == NSAlertFirstButtonReturn
            ? [accessory.keyField.stringValue dataUsingEncoding:NSUTF8StringEncoding] : nil;
        [accessory clearKey];
        if (result != NSAlertFirstButtonReturn) return -1;
        if (!bytes.length || bytes.length > capacity) return 0;
        [bytes getBytes:storage length:bytes.length];
        return (int)bytes.length;
    }
}

// The Rust output worker owns one retained opaque token at a time. ALL AppKit
// interactions (including destruction) run on the main queue. The app never
// synchronously waits on the output worker from the main thread.
@interface SIPUTARVideo : NSObject <NSWindowDelegate>
@property(nonatomic,strong) AVPlayer *player;
@property(nonatomic,strong) NSWindow *window;
@property(nonatomic,assign) BOOL finished;
@property(nonatomic,assign) BOOL failed;
@property(nonatomic,assign) BOOL paused;
@property(nonatomic,assign) NSTimeInterval lastProgress;
@property(nonatomic,assign) int64_t lastPosition;
@end
@implementation SIPUTARVideo
- (void)windowWillClose:(NSNotification *)note {
    [self.player pause]; self.finished = YES;
}
- (void)didEnd:(NSNotification *)note { self.finished = YES; }
- (void)didFail:(NSNotification *)note { self.failed = YES; }
@end

static void on_main(dispatch_block_t body) {
    if ([NSThread isMainThread]) body();
    else dispatch_sync(dispatch_get_main_queue(), body);
}
static NSTimeInterval uptime(void) { return NSProcessInfo.processInfo.systemUptime; }

void *siputar_video_open(const char *filename, float volume) {
    __block void *ret = NULL;
    on_main(^{
        @autoreleasepool {
            NSString *path = [NSString stringWithUTF8String:filename];
            if (!path.isAbsolutePath) return;
            AVPlayerItem *item = [AVPlayerItem playerItemWithURL:[NSURL fileURLWithPath:path]];
            if (!item) return;
            SIPUTARVideo *token = [SIPUTARVideo new];
            token.player = [AVPlayer playerWithPlayerItem:item];
            token.player.volume = fmaxf(0.0f,fminf(1.0f,volume));
            token.player.actionAtItemEnd = AVPlayerActionAtItemEndPause;
            NSUInteger style = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable | NSWindowStyleMaskMiniaturizable;
            NSWindow *w = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,720,405)
                styleMask:style backing:NSBackingStoreBuffered defer:NO];
            w.releasedWhenClosed = NO;
            w.delegate = token;
            w.title = path.lastPathComponent;
            w.minSize = NSMakeSize(360,210);
            AVPlayerView *view = [[AVPlayerView alloc] initWithFrame:w.contentView.bounds];
            view.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
            view.player = token.player;
            view.controlsStyle = AVPlayerViewControlsStyleNone;
            w.contentView = view;
            token.window = w;
            [w center];
            [w orderFront:nil];
            NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
            [center addObserver:token selector:@selector(didEnd:) name:AVPlayerItemDidPlayToEndTimeNotification object:item];
            [center addObserver:token selector:@selector(didFail:) name:AVPlayerItemFailedToPlayToEndTimeNotification object:item];
            token.lastProgress = uptime();
            [token.player play];
            ret = (__bridge_retained void *)token;
        }
    });
    return ret;
}

static int64_t ms(CMTime time) {
    double n = CMTimeGetSeconds(time);
    return isfinite(n) && n >= 0 && n < 1.0e10 ? (int64_t)(n * 1000.0) : -1;
}
int siputar_video_status(void *token, int64_t *elapsed, int64_t *duration) {
    __block int status = 0;
    on_main(^{
        @autoreleasepool {
            SIPUTARVideo *v = (__bridge SIPUTARVideo *)token;
            *elapsed = ms(v.player.currentTime);
            *duration = ms(v.player.currentItem.duration);
            if (*elapsed != v.lastPosition || v.paused) {
                v.lastPosition = *elapsed;
                v.lastProgress = uptime();
            }
            if (v.finished) status = 1;
            else if (v.failed || v.player.status == AVPlayerStatusFailed ||
                  v.player.currentItem.status == AVPlayerItemStatusFailed) status = -1;
            else if (uptime() - v.lastProgress > 20) status = -2;
        }
    });
    return status;
}
void siputar_video_pause(void *token, int pause) {
    on_main(^{
        SIPUTARVideo *v = (__bridge SIPUTARVideo *)token;
        v.paused = pause != 0;
        v.lastProgress = uptime();
        if (pause) [v.player pause]; else [v.player play];
    });
}
void siputar_video_seek(void *token, int delta, int pause) {
    on_main(^{
        SIPUTARVideo *v = (__bridge SIPUTARVideo *)token;
        int64_t t = MAX(0,ms(v.player.currentTime) + (int64_t)delta * 1000);
        int64_t total = ms(v.player.currentItem.duration);
        if (total > 0) t = MIN(t,total-1);
        [v.player seekToTime:CMTimeMake(t,1000)];
        v.lastProgress = uptime();
        if (!pause) [v.player play];
    });
}
void siputar_video_close(void *token) {
    on_main(^{
        @autoreleasepool {
            SIPUTARVideo *v = (__bridge_transfer SIPUTARVideo *)token;
            [NSNotificationCenter.defaultCenter removeObserver:v];
            [v.player pause];
            v.window.delegate = nil;
            [v.window close];
            [v.player replaceCurrentItemWithPlayerItem:nil];
        }
    });
}

// Regression CLI only. Cancel the subprocess's own picker. Do not select or
// read any file, and never send global keystrokes.
bool siputar_smoke_cancel_panel(void) {
    if (![NSThread isMainThread]) return false;
    for (NSWindow *w in NSApp.windows) {
        NSWindow *sheet=w.attachedSheet;
        if ([sheet isKindOfClass:NSOpenPanel.class]) {
            [w endSheet:sheet returnCode:NSModalResponseCancel];
            return true;
        }
        if ([w isKindOfClass:NSOpenPanel.class] && w.sheetParent) {
            [w.sheetParent endSheet:w returnCode:NSModalResponseCancel];
            return true;
        }
    }
    return false;
}

#import <CoreGraphics/CoreGraphics.h>

static NSPanel *siputar_panel(void *gpui_view) {
    if (![NSThread isMainThread] || !gpui_view) return nil;
    NSWindow *window = ((__bridge NSView *)gpui_view).window;
    if (![window isKindOfClass:NSPanel.class]) return nil;
    NSPanel *panel = (NSPanel *)window;
    return (panel.styleMask & NSWindowStyleMaskNonactivatingPanel) ? panel : nil;
}

bool siputar_present_miniplayer(void *gpui_view, bool explicit_focus, bool initial) {
    NSPanel *panel = siputar_panel(gpui_view);
    if (!panel) return false;
    panel.floatingPanel = YES;
    panel.hidesOnDeactivate = NO;
    panel.becomesKeyOnlyIfNeeded = YES;
    panel.level = NSFloatingWindowLevel;
    panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorFullScreenAuxiliary | NSWindowCollectionBehaviorIgnoresCycle;

    // Use AppKit's actual visible frame instead of GPUI's primary-screen
    // coordinates. Preserve a user-dragged panel unless it no longer fits a screen.
    NSRect frame = panel.frame;
    NSScreen *pointerScreen = nil;
    BOOL onScreen = NO;
    NSPoint pointer = NSEvent.mouseLocation;
    for (NSScreen *screen in NSScreen.screens) {
        if (NSPointInRect(pointer, screen.frame)) pointerScreen = screen;
        if (NSIntersectsRect(frame, screen.visibleFrame)) onScreen = YES;
    }
    NSScreen *screen = pointerScreen ?: panel.screen ?: NSScreen.mainScreen;
    if (screen && (initial || !onScreen)) {
        NSRect work = screen.visibleFrame;
        frame.size.width = MIN(frame.size.width, NSWidth(work));
        frame.size.height = MIN(frame.size.height, NSHeight(work));
        frame.origin.x = MAX(NSMinX(work), NSMaxX(work) - frame.size.width - 18.0);
        frame.origin.y = MAX(NSMinY(work), NSMaxY(work) - frame.size.height - 16.0);
        [panel setFrame:frame display:NO];
    }

    if (panel.isMiniaturized) {
        if (!explicit_focus) return true;
        [panel deminiaturize:nil];
    }
    // Unlike orderFront:, this works while another app owns the key window.
    // It doesn't activate SIPUTAR or change the main/key window.
    [panel orderFrontRegardless];
    if (explicit_focus) [panel makeKeyWindow];
    return true;
}

int32_t siputar_foreground_pid(void) {
    // Test only: no application names, titles, screenshots, or raw window list leave this process.
    return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
}

// Return flags to the silent smoke test. 1 = visible NSPanel without focus,
// 2 = same external foreground app, 4 = mini-player in WindowServer's on-screen
// list, 8 = external app has a normal on-screen window, 16 = panel orders above it.
uint32_t siputar_miniplayer_test_flags(void *gpui_view, int32_t expected_front) {
    NSPanel *panel = siputar_panel(gpui_view);
    if (!panel) return 0;
    uint32_t flags = 0;
    if (panel.isVisible && !panel.isKeyWindow && panel.level == NSFloatingWindowLevel)
        flags |= 1;
    if (expected_front > 0 && expected_front != NSProcessInfo.processInfo.processIdentifier &&
        siputar_foreground_pid() == expected_front) flags |= 2;
    CFArrayRef result = CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID);
    if (!result) return flags;
    NSArray<NSDictionary *> *windows = CFBridgingRelease(result);
    NSInteger panelPosition = NSNotFound, frontPosition = NSNotFound;
    for (NSUInteger i = 0; i < windows.count; i++) {
        NSDictionary *entry = windows[i];
        NSNumber *number = entry[(__bridge NSString *)kCGWindowNumber];
        NSNumber *pid = entry[(__bridge NSString *)kCGWindowOwnerPID];
        NSNumber *level = entry[(__bridge NSString *)kCGWindowLayer];
        if (number.integerValue == panel.windowNumber &&
            pid.intValue == NSProcessInfo.processInfo.processIdentifier) panelPosition = i;
        if (frontPosition == NSNotFound && pid.intValue == expected_front &&
            level.integerValue == NSNormalWindowLevel) frontPosition = i;
    }
    if (panelPosition != NSNotFound) flags |= 4;
    if (frontPosition != NSNotFound) {
        flags |= 8;
        if (panelPosition < frontPosition) flags |= 16;
    }
    return flags;
}

bool siputar_hide_miniplayer(void *gpui_view) {
    NSPanel *panel = siputar_panel(gpui_view);
    if (!panel) return false;
    [panel orderOut:nil];
    return true;
}

bool siputar_miniplayer_hidden(void *gpui_view, int32_t expected_front) {
    NSPanel *panel = siputar_panel(gpui_view);
    if (!panel || panel.isVisible || expected_front <= 0 ||
        expected_front == NSProcessInfo.processInfo.processIdentifier ||
        siputar_foreground_pid() != expected_front) return false;
    CFArrayRef result = CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID);
    if (!result) return false;
    NSArray<NSDictionary *> *windows = CFBridgingRelease(result);
    for (NSDictionary *entry in windows) {
        if ([entry[(__bridge NSString *)kCGWindowNumber] integerValue] == panel.windowNumber &&
            [entry[(__bridge NSString *)kCGWindowOwnerPID] intValue] == NSProcessInfo.processInfo.processIdentifier)
            return false;
    }
    return true;
}
