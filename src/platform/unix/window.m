// Included by vision.m to share the native menus and localized strings.
#import <WebKit/WebKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <Carbon/Carbon.h>

static NSString *readFrame(void) {
    char *line = NULL;
    size_t size = 0;
    ssize_t count = getline(&line, &size, stdin);
    NSString *s = count > 0 ? [[NSString alloc] initWithBytes:line length:count encoding:NSUTF8StringEncoding] : nil;
    free(line);
    return s;
}
@interface SnapWindow : NSObject<NSWindowDelegate,WKNavigationDelegate,WKScriptMessageHandler>
@property(strong) NSWindow *window;
@property(strong) WKWebView *view;
@property(strong) NSNumber *captureSeq;
@property(strong) NSProgressIndicator *spinner;
@end
@implementation SnapWindow
- (void)windowWillClose:(NSNotification *)note { [NSApp terminate:nil]; }
- (void)webView:(WKWebView *)v decidePolicyForNavigationAction:(WKNavigationAction *)a
    decisionHandler:(void (^)(WKNavigationActionPolicy))decision {
    decision(a.targetFrame.isMainFrame && [a.request.URL.absoluteString isEqualToString:@"about:blank"]
             ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)userContentController:(WKUserContentController *)c didReceiveScriptMessage:(WKScriptMessage *)m {
    if (!m.frameInfo.isMainFrame || ![m.body isKindOfClass:NSString.class]) return;
    NSDictionary *req = [NSJSONSerialization JSONObjectWithData:[m.body dataUsingEncoding:NSUTF8StringEncoding] options:0 error:NULL];
    if (![req isKindOfClass:NSDictionary.class]) return;
    if ([req[@"action"] isEqual:@"ready"]) {
        [self.spinner stopAnimation:nil];
        [self.spinner removeFromSuperview];
        self.spinner = nil;
    }
    if ([req[@"action"] isEqual:@"quit"]) { [NSApp terminate:nil]; return; }
    if ([req[@"action"] isEqual:@"capture"]) {
        self.captureSeq = req[@"seq"];
        [self.window orderOut:nil];
    }
    puts([m.body UTF8String]);
    fflush(stdout);
}
@end

void snap_webview(void) {
    @autoreleasepool {
        NSString *line = readFrame();
        if (!line) return;
        NSArray *payload = [NSJSONSerialization JSONObjectWithData:[line dataUsingEncoding:NSUTF8StringEncoding] options:0 error:NULL];
        if (![payload isKindOfClass:NSArray.class] || ![payload.firstObject isKindOfClass:NSString.class]) return;
        panel(@"Snapling");
        SnapWindow *shell = [SnapWindow new];
        shell.window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,640,516)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
            backing:NSBackingStoreBuffered defer:NO];
        shell.window.title = localized(@"轻划");
        shell.window.contentMinSize = NSMakeSize(460,360);
        shell.window.delegate = shell;
        shell.window.releasedWhenClosed = NO;
        WKWebViewConfiguration *config = [WKWebViewConfiguration new];
        config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
        [config.userContentController addScriptMessageHandler:shell name:@"snapling"];
        shell.view = [[WKWebView alloc] initWithFrame:shell.window.contentView.bounds configuration:config];
        shell.view.navigationDelegate = shell;
        shell.window.contentView = shell.view;
        shell.spinner = [[NSProgressIndicator alloc] initWithFrame:NSMakeRect(304,242,32,32)];
        shell.spinner.style = NSProgressIndicatorStyleSpinning;
        shell.spinner.autoresizingMask = NSViewMinXMargin | NSViewMaxXMargin | NSViewMinYMargin | NSViewMaxYMargin;
        [shell.view addSubview:shell.spinner];
        [shell.spinner startAnimation:nil];
        [shell.window center];
        [shell.window makeKeyAndOrderFront:nil];
        // Let AppKit draw the shell before WebKit launches its content process.
        dispatch_async(dispatch_get_main_queue(), ^{
            [shell.view loadHTMLString:payload.firstObject baseURL:nil];
        });
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
            while (1) @autoreleasepool {
                NSString *msg = readFrame();
                dispatch_async(dispatch_get_main_queue(), ^{
                    if (!msg) { [NSApp terminate:nil]; return; }
                    if (shell.captureSeq) {
                        NSDictionary *reply = [NSJSONSerialization JSONObjectWithData:[msg dataUsingEncoding:NSUTF8StringEncoding] options:0 error:NULL];
                        if ([shell.captureSeq isEqual:reply[@"seq"]]) {
                            shell.captureSeq = nil;
                            [shell.window makeKeyAndOrderFront:nil];
                            [NSApp activateIgnoringOtherApps:YES];
                        }
                    }
                    [shell.view evaluateJavaScript:[NSString stringWithFormat:@"window.reply(%@)",msg] completionHandler:nil];
                });
                if (!msg) break;
            }
        });
        [NSApp run];
    }
}

char *snap_files(const char *save, int many) {
    @autoreleasepool {
        panel(@"Snapling");
        NSMutableArray *paths = [NSMutableArray array];
        if (*save) {
            NSSavePanel *dest = [NSSavePanel savePanel];
            dest.nameFieldStringValue = [NSString stringWithUTF8String:save];
            if ([dest runModal] == NSModalResponseOK) [paths addObject:dest.URL.path];
        } else {
            NSOpenPanel *src = [NSOpenPanel openPanel];
            src.canChooseDirectories = many < 0;
            src.canChooseFiles = many >= 0;
            src.allowsMultipleSelection = many > 0;
            if ([src runModal] == NSModalResponseOK)
                for (NSURL *url in src.URLs) if (url.fileURL) [paths addObject:url.path];
        }
        NSData *data = [NSJSONSerialization dataWithJSONObject:paths options:0 error:NULL];
        return data ? strndup(data.bytes,data.length) : NULL;
    }
}
void snap_copy(const unsigned char *bytes, size_t n, int png) {
    @autoreleasepool {
        NSPasteboard *board = NSPasteboard.generalPasteboard;
        [board clearContents];
        [board setData:[NSData dataWithBytes:bytes length:n] forType:png ? NSPasteboardTypePNG : NSPasteboardTypeString];
    }
}

static id attribute(AXUIElementRef element, CFStringRef name) {
    CFTypeRef value = NULL;
    AXUIElementCopyAttributeValue(element,name,&value);
    return CFBridgingRelease(value);
}
char *snap_selection(void) {
    @autoreleasepool {
        if (!AXIsProcessTrusted()) return NULL;
        AXUIElementRef root = AXUIElementCreateSystemWide();
        id focus = attribute(root,kAXFocusedUIElementAttribute);
        CFRelease(root);
        if (!focus || CFGetTypeID((__bridge CFTypeRef)focus) != AXUIElementGetTypeID()) return NULL;
        AXUIElementRef element = (__bridge AXUIElementRef)focus;
        if ([attribute(element,kAXSubroleAttribute) isEqual:@"AXSecureTextField"]) return NULL;
        NSString *text = attribute(element,kAXSelectedTextAttribute);
        return [text isKindOfClass:NSString.class] && text.length <= 8192 ? strdup(text.UTF8String) : NULL;
    }
}

static NSString *snapExe;
static NSTask *activePanel;
static void launch(NSString *arg) {
    if (activePanel.running) {
        [[NSRunningApplication runningApplicationWithProcessIdentifier:activePanel.processIdentifier]
            activateWithOptions:NSApplicationActivateIgnoringOtherApps];
        return;
    }
    activePanel = [NSTask new];
    activePanel.executableURL = [NSURL fileURLWithPath:snapExe];
    activePanel.arguments = @[arg];
    [activePanel launchAndReturnError:NULL];
}
static OSStatus hotkey(EventHandlerCallRef next, EventRef event, void *data) {
    EventHotKeyID key;
    if (GetEventParameter(event,kEventParamDirectObject,typeEventHotKeyID,NULL,sizeof(key),NULL,&key) != noErr)
        return eventNotHandledErr;
    launch(key.id == 1 ? @"--home" : key.id == 2 ? @"--selection" : @"--snip");
    return noErr;
}
@interface SnapMenu : NSObject
@end
@implementation SnapMenu
- (void)openPanel:(id)sender { launch(@"--home"); }
- (void)capture:(id)sender { launch(@"--capture"); }
@end
void snap_watch(const char *exe) {
    @autoreleasepool {
        snapExe = [NSString stringWithUTF8String:exe];
        NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES};
        AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        NSStatusItem *item = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
        item.button.image = [NSImage imageWithSystemSymbolName:@"bird.fill" accessibilityDescription:@"Snapling"];
        if (!item.button.image) item.button.title = @"Snapling";
        NSMenu *menu = [NSMenu new];
        __attribute__((objc_precise_lifetime)) SnapMenu *target = [SnapMenu new];
        [menu addItemWithTitle:localized(@"打开轻划") action:@selector(openPanel:) keyEquivalent:@""].target = target;
        [menu addItemWithTitle:localized(@"截图翻译") action:@selector(capture:) keyEquivalent:@""].target = target;
        [menu addItemWithTitle:localized(@"退出轻划") action:@selector(terminate:) keyEquivalent:@""];
        item.menu = menu;
        EventTypeSpec event = {kEventClassKeyboard,kEventHotKeyPressed};
        InstallApplicationEventHandler(hotkey,1,&event,NULL,NULL);
        UInt32 codes[] = {kVK_ANSI_Q,kVK_ANSI_T,kVK_ANSI_S};
        EventHotKeyRef refs[3];
        for (UInt32 i=0;i<3;i++) {
            EventHotKeyID key = {'snap',i+1};
            RegisterEventHotKey(codes[i],optionKey | (i ? controlKey : 0),key,GetApplicationEventTarget(),0,&refs[i]);
        }
        id monitor = [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskOtherMouseDown handler:^(NSEvent *event){
            if (event.buttonNumber == 2 && !(event.modifierFlags & (NSEventModifierFlagShift|NSEventModifierFlagCommand|NSEventModifierFlagControl|NSEventModifierFlagOption)))
                launch(@"--selection");
        }];
        [NSApp run];
        if (monitor) [NSEvent removeMonitor:monitor];
        (void)target.description;
    }
}

int snap_clear_key(const char *provider) {
    @autoreleasepool {
        OSStatus status = SecItemDelete((__bridge CFDictionaryRef)credential(provider));
        return status == errSecSuccess || status == errSecItemNotFound;
    }
}
int snap_confirm(const char *message,const char *action) {
    @autoreleasepool {
        NSAlert *dialog = panel(localized(@"轻划"));
        NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(0,0,400,160)];
        scroll.hasVerticalScroller = YES;
        NSTextView *body = [[NSTextView alloc] initWithFrame:scroll.contentView.bounds];
        body.editable = NO;
        body.font = [NSFont systemFontOfSize:15];
        body.string = [NSString stringWithUTF8String:message];
        scroll.documentView = body;
        dialog.accessoryView = scroll;
        [dialog addButtonWithTitle:localized(@"取消")];
        [dialog addButtonWithTitle:[NSString stringWithUTF8String:action]];
        return [dialog runModal] == NSAlertSecondButtonReturn;
    }
}
