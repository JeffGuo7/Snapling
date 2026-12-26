// Small macOS bridge. All UI calls run on the main thread.
#import <AppKit/AppKit.h>
#import <Security/Security.h>
#import <Vision/Vision.h>
#include <stdlib.h>
#include <string.h>

static NSAlert *panel(NSString *title) {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    if (!NSApp.mainMenu) {
        NSMenu *bar = [NSMenu new];
        [bar addItemWithTitle:@"轻划" action:NULL keyEquivalent:@""];
        NSMenuItem *edit = [bar addItemWithTitle:@"编辑" action:NULL keyEquivalent:@""];
        edit.submenu = [[NSMenu alloc] initWithTitle:@"编辑"];
        [edit.submenu addItemWithTitle:@"全选" action:@selector(selectAll:) keyEquivalent:@"a"];
        [edit.submenu addItemWithTitle:@"复制" action:@selector(copy:) keyEquivalent:@"c"];
        [edit.submenu addItemWithTitle:@"粘贴" action:@selector(paste:) keyEquivalent:@"v"];
        [edit.submenu addItemWithTitle:@"剪切" action:@selector(cut:) keyEquivalent:@"x"];
        NSApp.mainMenu = bar;
    }
    [NSApp activateIgnoringOtherApps:YES];
    NSAlert *dialog = [NSAlert new];
    dialog.messageText = title;
    return dialog;
}

int snap_choose(const char *title, const char *json) {
    @autoreleasepool {
        NSArray *names = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)]
            options:0 error:NULL];
        if (!names.count) return -1;
        NSAlert *dialog = panel([NSString stringWithUTF8String:title]);
        NSPopUpButton *choices = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(0,0,340,30) pullsDown:NO];
        [choices addItemsWithTitles:names];
        dialog.accessoryView = choices;
        [dialog addButtonWithTitle:@"确定"];
        [dialog addButtonWithTitle:@"取消"];
        return [dialog runModal] == NSAlertFirstButtonReturn ? (int)choices.indexOfSelectedItem : -1;
    }
}

static NSMutableDictionary *credential(const char *provider) {
    return [@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService:@"Snapling",
        (__bridge id)kSecAttrAccount:[NSString stringWithUTF8String:provider]} mutableCopy];
}
char *snap_key(const char *provider) {
    @autoreleasepool {
        NSMutableDictionary *query = credential(provider);
        query[(__bridge id)kSecReturnData] = @YES;
        CFTypeRef data = NULL;
        if (SecItemCopyMatching((__bridge CFDictionaryRef)query, &data) != errSecSuccess) return NULL;
        NSString *key = [[NSString alloc] initWithData:CFBridgingRelease(data) encoding:NSUTF8StringEncoding];
        return key.length ? strdup(key.UTF8String) : NULL;
    }
}

int snap_store(const char *provider) {
    @autoreleasepool {
        NSAlert *dialog = panel(@"保存到钥匙串");
        NSSecureTextField *field = [[NSSecureTextField alloc] initWithFrame:NSMakeRect(0,0,370,28)];
        field.placeholderString = @"输入 API 密钥，留空沿用已保存的密钥";
        dialog.accessoryView = field;
        [dialog.window setInitialFirstResponder:field];
        [dialog addButtonWithTitle:@"保存"];
        [dialog addButtonWithTitle:@"取消"];
        if ([dialog runModal] != NSAlertFirstButtonReturn) return 0;
        if (!field.stringValue.length) return 1;
        NSMutableDictionary *query = credential(provider);
        NSDictionary *value = @{(__bridge id)kSecValueData:[field.stringValue dataUsingEncoding:NSUTF8StringEncoding]};
        OSStatus status = SecItemUpdate((__bridge CFDictionaryRef)query,(__bridge CFDictionaryRef)value);
        if (status == errSecItemNotFound) {
            [query addEntriesFromDictionary:value];
            status = SecItemAdd((__bridge CFDictionaryRef)query,NULL);
        }
        return status == errSecSuccess ? 1 : -1;
    }
}

char *snap_plugin_file(void) {
    @autoreleasepool {
        NSOpenPanel *picker = [NSOpenPanel openPanel];
        picker.message = @"选择要导入的 .snapling 插件文件";
        if ([picker runModal] != NSModalResponseOK || ![picker.URL isFileURL]) return NULL;
        return strdup(picker.URL.path.UTF8String);
    }
}

char *snap_prompt(const char *title, const char *hint, const char *action) {
    @autoreleasepool {
        NSAlert *dialog = panel([NSString stringWithUTF8String:title]);
        NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(0,0,370,28)];
        field.placeholderString = [NSString stringWithUTF8String:hint];
        dialog.accessoryView = field;
        [dialog.window setInitialFirstResponder:field];
        [dialog addButtonWithTitle:[NSString stringWithUTF8String:action]];
        [dialog addButtonWithTitle:@"取消"];
        if ([dialog runModal] != NSAlertFirstButtonReturn) return NULL;
        return strdup(field.stringValue.UTF8String);
    }
}

void snap_show(const char *text) {
    @autoreleasepool {
        NSAlert *dialog = panel(@"轻划");
        NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(0,0,380,140)];
        scroll.hasVerticalScroller = YES;
        NSTextView *body = [[NSTextView alloc] initWithFrame:scroll.contentView.bounds];
        body.editable = NO;
        body.selectable = YES;
        body.font = [NSFont systemFontOfSize:16];
        body.string = [NSString stringWithUTF8String:text];
        scroll.documentView = body;
        dialog.accessoryView = scroll;
        [dialog addButtonWithTitle:@"完成"];
        [dialog addButtonWithTitle:@"复制"];
        if ([dialog runModal] == NSAlertSecondButtonReturn) {
            NSPasteboard *paste = [NSPasteboard generalPasteboard];
            [paste clearContents];
            [paste setString:body.string forType:NSPasteboardTypeString];
        }
    }
}

void snap_free(char *text) { free(text); }

char *snap_vision(const unsigned char *pixels, int width, int height) {
    @autoreleasepool {
        CGDataProviderRef data = CGDataProviderCreateWithData(NULL,pixels,(size_t)width*height,NULL);
        CGColorSpaceRef gray = CGColorSpaceCreateDeviceGray();
        if (!data || !gray) {
            if (gray) CGColorSpaceRelease(gray);
            if (data) CGDataProviderRelease(data);
            return NULL;
        }
        CGImageRef image = CGImageCreate(width,height,8,8,width,gray,kCGImageAlphaNone,data,NULL,false,kCGRenderingIntentDefault);
        CGColorSpaceRelease(gray);
        CGDataProviderRelease(data);
        if (!image) return NULL;
        VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCGImage:image options:@{}];
        CGImageRelease(image);
        VNRecognizeTextRequest *request = [VNRecognizeTextRequest new];
        request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
        request.recognitionLanguages = @[@"zh-Hans",@"en-US"];
        request.usesLanguageCorrection = YES;
        if (![handler performRequests:@[request] error:NULL]) return NULL;
        NSMutableArray<NSString *> *lines = [NSMutableArray array];
        for (VNRecognizedTextObservation *line in request.results) {
            NSString *word = [line topCandidates:1].firstObject.string;
            if (word.length) [lines addObject:word];
        }
        return strdup([lines componentsJoinedByString:@"\n"].UTF8String);
    }
}
