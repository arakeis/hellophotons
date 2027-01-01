#import <AppKit/AppKit.h>
#import <objc/runtime.h>

// Le Dock et le menu natif envoient terminate: directement à NSApplication.
// Tao ne relaie pas cette demande à Tauri avant la fin du processus.
bool hp_install_quit_guard(NSWindow *window) {
    id<NSApplicationDelegate> delegate = NSApp.delegate;
    SEL selector = @selector(applicationShouldTerminate:);
    const char *types = protocol_getMethodDescription(
        @protocol(NSApplicationDelegate), selector, NO, YES).types;
    if (!delegate || !types || [delegate respondsToSelector:selector]) return false;

    __weak NSWindow *mainWindow = window;
    IMP guard = imp_implementationWithBlock(^NSApplicationTerminateReply(__unused id self, NSApplication *sender) {
        NSWindow *target = mainWindow;
        if (!target) return NSTerminateNow;
        // Rendre la main à AppKit avant de demander la fermeture. La WebView
        // doit rester libre de répondre, y compris au sélecteur d'enregistrement.
        dispatch_async(dispatch_get_main_queue(), ^{
            [sender activateIgnoringOtherApps:YES];
            [target makeKeyAndOrderFront:nil];
            [target performClose:nil];
        });
        return NSTerminateCancel;
    });
    // Ajouter uniquement la méthode absente, sans remplacer le délégué de Tao.
    if (!class_addMethod(object_getClass(delegate), selector, guard, types)) {
        imp_removeBlock(guard);
        return false;
    }
    NSApp.delegate = nil;
    NSApp.delegate = delegate;
    return true;
}

// Conserver le jeton pendant le calcul, sans maintenir l'écran allumé.
void *hp_begin_stack(void) {
    id token = [NSProcessInfo.processInfo beginActivityWithOptions:NSActivityUserInitiated | NSActivityIdleSystemSleepDisabled
                                                         reason:@"HelloPhotons stacking"];
    return (__bridge_retained void *)token;
}

void hp_end_stack(void *token) {
    [NSProcessInfo.processInfo endActivity:(__bridge_transfer id)token];
}
