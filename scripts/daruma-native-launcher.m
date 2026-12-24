// Daruma Native launcher for the macOS app bundle.
//
// Finder opens a .drmi file by sending an Apple Event to the bundle, not by
// adding the path to argv. This small accessory app receives those document
// events, starts edo-host when no host is listening, runs daruma-native with
// --open FILE, and stops the host it started when the last window exits.

#import <Cocoa/Cocoa.h>
#import <arpa/inet.h>
#import <errno.h>
#import <fcntl.h>
#import <signal.h>
#import <sys/socket.h>
#import <sys/time.h>
#import <unistd.h>

static volatile sig_atomic_t gHostPid = 0;
static volatile sig_atomic_t gTerminateRequested = 0;

static void requestTerminate(int sig) {
  (void)sig;
  gTerminateRequested = 1;
}

static BOOL portIsOpen(uint16_t port) {
  int fd = socket(AF_INET, SOCK_STREAM, 0);
  if (fd < 0) return NO;
  struct sockaddr_in addr;
  memset(&addr, 0, sizeof(addr));
  addr.sin_family = AF_INET;
  addr.sin_port = htons(port);
  addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  int flags = fcntl(fd, F_GETFL, 0);
  fcntl(fd, F_SETFL, flags | O_NONBLOCK);
  BOOL open = NO;
  int r = connect(fd, (struct sockaddr *)&addr, sizeof(addr));
  if (r == 0) {
    open = YES;
  } else if (errno == EINPROGRESS) {
    fd_set wfds;
    FD_ZERO(&wfds);
    FD_SET(fd, &wfds);
    struct timeval tv = {0, 150000};
    if (select(fd + 1, NULL, &wfds, NULL, &tv) > 0) {
      int err = 0;
      socklen_t len = sizeof(err);
      if (getsockopt(fd, SOL_SOCKET, SO_ERROR, &err, &len) == 0 && err == 0) {
        open = YES;
      }
    }
  }
  close(fd);
  return open;
}

@interface DarumaLauncher : NSObject <NSApplicationDelegate>
@property(nonatomic, copy) NSString *macOSDir;
@property(nonatomic, strong) NSMutableArray<NSTask *> *children;
@property(nonatomic, strong) NSTask *host;
@property(nonatomic) BOOL hostOwned;
@property(nonatomic, strong) NSMutableArray<NSString *> *queuedPaths;
@property(nonatomic) BOOL openScheduled;
@property(nonatomic) BOOL started;
@end

@implementation DarumaLauncher

- (instancetype)init {
  self = [super init];
  if (self) {
    _macOSDir = [[[NSBundle mainBundle] bundlePath]
        stringByAppendingPathComponent:@"Contents/MacOS"];
    _children = [NSMutableArray array];
    _queuedPaths = [NSMutableArray array];
  }
  return self;
}

- (BOOL)hostListening {
  return portIsOpen(8766) || portIsOpen(8767);
}

- (void)startHostIfNeeded {
  if ([self hostListening]) return;
  NSString *hostPath = [self.macOSDir stringByAppendingPathComponent:@"edo-host"];
  if (![[NSFileManager defaultManager] isExecutableFileAtPath:hostPath]) {
    NSLog(@"Daruma Native: edo-host is missing at %@", hostPath);
    return;
  }
  NSTask *task = [[NSTask alloc] init];
  task.executableURL = [NSURL fileURLWithPath:hostPath];
  task.arguments = @[ @"--serve" ];
  NSString *tmp = NSProcessInfo.processInfo.environment[@"TMPDIR"];
  if (tmp.length == 0) tmp = @"/tmp";
  NSString *logPath = [tmp stringByAppendingPathComponent:@"daruma-native-host.log"];
  int fd = open(logPath.fileSystemRepresentation, O_WRONLY | O_CREAT | O_TRUNC, 0644);
  if (fd >= 0) {
    NSFileHandle *fh = [[NSFileHandle alloc] initWithFileDescriptor:fd closeOnDealloc:YES];
    task.standardOutput = fh;
    task.standardError = fh;
  }
  task.terminationHandler = ^(NSTask *ended) {
    if (gHostPid == ended.processIdentifier) gHostPid = 0;
  };
  NSError *err = nil;
  if (![task launchAndReturnError:&err]) {
    NSLog(@"Daruma Native: could not start edo-host: %@", err);
    return;
  }
  self.host = task;
  self.hostOwned = YES;
  gHostPid = task.processIdentifier;
  // Wait for the socket the way the old shell launcher did, so the app's first
  // connection finds the host instead of racing it.
  for (int i = 0; i < 60; i++) {
    if ([self hostListening]) break;
    usleep(50000);
  }
}

- (void)startChildWithPath:(NSString *)path {
  NSString *exe = [self.macOSDir stringByAppendingPathComponent:@"daruma-native"];
  NSMutableArray<NSString *> *args = [NSMutableArray array];
  if (path.length > 0) {
    [args addObject:@"--open"];
    [args addObject:path];
  }
  NSTask *task = [[NSTask alloc] init];
  task.executableURL = [NSURL fileURLWithPath:exe];
  task.arguments = args;
  __weak DarumaLauncher *weakSelf = self;
  task.terminationHandler = ^(NSTask *ended) {
    dispatch_async(dispatch_get_main_queue(), ^{
      DarumaLauncher *strongSelf = weakSelf;
      if (strongSelf) [strongSelf childEnded:ended];
    });
  };
  NSError *err = nil;
  if (![task launchAndReturnError:&err]) {
    NSLog(@"Daruma Native: could not start daruma-native: %@", err);
    return;
  }
  [self.children addObject:task];
  // The launcher is an accessory app, so bring the real window forward.
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.3 * NSEC_PER_SEC)),
                 dispatch_get_main_queue(), ^{
                   NSRunningApplication *app =
                       [NSRunningApplication runningApplicationWithProcessIdentifier:
                                                 task.processIdentifier];
                   [app activateWithOptions:0];
                 });
}

- (void)stopOwnedHost {
  NSTask *host = self.host;
  if (self.hostOwned && host != nil) {
    if (host.running) {
      [host terminate];
      NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:2.0];
      while (host.running && deadline.timeIntervalSinceNow > 0) {
        usleep(20000);
      }
      if (host.running) kill(host.processIdentifier, SIGKILL);
    }
  }
  self.host = nil;
  self.hostOwned = NO;
  gHostPid = 0;
}

- (void)quitLauncher {
  [self stopOwnedHost];
  exit(0);
}

- (void)childEnded:(NSTask *)task {
  [self.children removeObjectIdenticalTo:task];
  if (self.children.count == 0) {
    [self quitLauncher];
  }
}

// The open window writes its port and token here (see native-app/src/instance.rs).
- (NSString *)openEndpointPath {
  NSArray<NSString *> *dirs =
      NSSearchPathForDirectoriesInDomains(NSCachesDirectory, NSUserDomainMask, YES);
  if (dirs.count > 0) {
    return [dirs[0] stringByAppendingPathComponent:@"daruma-native/daruma-native-open.json"];
  }
  NSString *tmp = NSTemporaryDirectory();
  if (tmp.length == 0) tmp = @"/tmp";
  return [tmp stringByAppendingPathComponent:@"daruma-native-open.json"];
}

// Hand a document to the window that is already open. Returns NO when no
// window answers, so the caller can retry or start one.
- (BOOL)sendOpenRequest:(NSString *)path {
  NSData *data = [NSData dataWithContentsOfFile:[self openEndpointPath]];
  if (data.length == 0) return NO;
  id info = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
  if (![info isKindOfClass:[NSDictionary class]]) return NO;
  NSNumber *port = ((NSDictionary *)info)[@"port"];
  NSString *token = ((NSDictionary *)info)[@"token"];
  if (![port isKindOfClass:[NSNumber class]] || ![token isKindOfClass:[NSString class]]) {
    return NO;
  }

  int fd = socket(AF_INET, SOCK_STREAM, 0);
  if (fd < 0) return NO;
  struct sockaddr_in addr;
  memset(&addr, 0, sizeof(addr));
  addr.sin_family = AF_INET;
  addr.sin_port = htons((uint16_t)port.unsignedShortValue);
  addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  int flags = fcntl(fd, F_GETFL, 0);
  fcntl(fd, F_SETFL, flags | O_NONBLOCK);
  BOOL connected = NO;
  int r = connect(fd, (struct sockaddr *)&addr, sizeof(addr));
  if (r == 0) {
    connected = YES;
  } else if (errno == EINPROGRESS) {
    fd_set wfds;
    FD_ZERO(&wfds);
    FD_SET(fd, &wfds);
    struct timeval tv = {0, 500000};
    if (select(fd + 1, NULL, &wfds, NULL, &tv) > 0) {
      int err = 0;
      socklen_t len = sizeof(err);
      if (getsockopt(fd, SOL_SOCKET, SO_ERROR, &err, &len) == 0 && err == 0) {
        connected = YES;
      }
    }
  }
  if (!connected) {
    close(fd);
    return NO;
  }
  fcntl(fd, F_SETFL, flags);
  struct timeval io = {0, 800000};
  setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &io, sizeof(io));
  setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &io, sizeof(io));

  NSData *json = [NSJSONSerialization dataWithJSONObject:@{@"token" : token, @"open" : path}
                                                 options:0
                                                   error:NULL];
  if (json == nil) {
    close(fd);
    return NO;
  }
  NSMutableData *message = [json mutableCopy];
  [message appendBytes:"\n" length:1];
  const char *bytes = message.bytes;
  size_t left = message.length;
  BOOL wrote = YES;
  while (left > 0) {
    ssize_t n = send(fd, bytes, left, 0);
    if (n <= 0) {
      wrote = NO;
      break;
    }
    bytes += n;
    left -= (size_t)n;
  }
  BOOL ok = NO;
  if (wrote) {
    char reply[256];
    ssize_t n = recv(fd, reply, sizeof(reply) - 1, 0);
    if (n > 0) {
      NSData *replyData = [NSData dataWithBytes:reply length:(NSUInteger)n];
      id answer = [NSJSONSerialization JSONObjectWithData:replyData options:0 error:NULL];
      if ([answer isKindOfClass:[NSDictionary class]] &&
          [((NSDictionary *)answer)[@"ok"] isEqual:@YES]) {
        ok = YES;
      }
    }
  }
  close(fd);
  return ok;
}

// Bring the app window forward after a document was handed to it.
- (void)activateRunningChild {
  for (NSTask *task in self.children) {
    if (!task.running) continue;
    NSRunningApplication *app =
        [NSRunningApplication runningApplicationWithProcessIdentifier:task.processIdentifier];
    [app activateWithOptions:0];
    break;
  }
}

// Give a document to the running window instead of starting a second process.
// A window that was just launched may still be registering its endpoint, so
// retry briefly. Starting another process cannot help when the open window
// never answers, because it cannot take over the single-window lock.
- (void)deliverOpenPath:(NSString *)path attempt:(int)attempt {
  if (self.children.count == 0) {
    [self startChildWithPath:path];
    return;
  }
  if ([self sendOpenRequest:path]) {
    [self activateRunningChild];
    return;
  }
  if (attempt < 20) {
    __weak DarumaLauncher *weakSelf = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.15 * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
                     DarumaLauncher *strongSelf = weakSelf;
                     if (strongSelf) [strongSelf deliverOpenPath:path attempt:attempt + 1];
                   });
    return;
  }
  NSLog(@"Daruma Native: the open window did not answer the open request for %@", path);
}

- (void)queueOpenPaths:(NSArray<NSString *> *)paths {
  NSFileManager *fm = NSFileManager.defaultManager;
  for (NSString *path in paths) {
    if (path.length == 0 || ![fm fileExistsAtPath:path]) continue;
    if (![self.queuedPaths containsObject:path]) [self.queuedPaths addObject:path];
  }
  if (self.queuedPaths.count == 0 || self.openScheduled) return;
  self.openScheduled = YES;
  __weak DarumaLauncher *weakSelf = self;
  dispatch_async(dispatch_get_main_queue(), ^{
    DarumaLauncher *strongSelf = weakSelf;
    if (!strongSelf) return;
    strongSelf.openScheduled = NO;
    NSArray<NSString *> *open = [strongSelf.queuedPaths copy];
    [strongSelf.queuedPaths removeAllObjects];
    if (open.count == 0) return;
    if (!strongSelf.started) {
      strongSelf.started = YES;
      [strongSelf startHostIfNeeded];
    }
    for (NSString *path in open) {
      [strongSelf deliverOpenPath:path attempt:0];
    }
  });
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
  (void)notification;
  [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
  signal(SIGTERM, requestTerminate);
  signal(SIGINT, requestTerminate);
  signal(SIGHUP, requestTerminate);
  [NSTimer scheduledTimerWithTimeInterval:0.1
                                  repeats:YES
                                    block:^(NSTimer *timer) {
                                      (void)timer;
                                      if (gTerminateRequested) {
                                        gTerminateRequested = 0;
                                        [NSApp terminate:nil];
                                      }
                                    }];
  NSArray<NSString *> *args = NSProcessInfo.processInfo.arguments;
  NSMutableArray<NSString *> *initial = [NSMutableArray array];
  for (NSUInteger i = 1; i < args.count; i++) {
    NSString *arg = args[i];
    if ([arg isEqualToString:@"--open"] && i + 1 < args.count) {
      [initial addObject:args[++i]];
    } else if (![arg hasPrefix:@"-"] &&
               [NSFileManager.defaultManager fileExistsAtPath:arg]) {
      [initial addObject:arg];
    }
  }
  if (initial.count > 0) {
    [self queueOpenPaths:initial];
    return;
  }
  // Wait one short turn so an Apple Event open document from Finder lands
  // before an untitled window starts.
  __weak DarumaLauncher *weakSelf = self;
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.35 * NSEC_PER_SEC)),
                 dispatch_get_main_queue(), ^{
                   DarumaLauncher *strongSelf = weakSelf;
                   if (!strongSelf || strongSelf.started) return;
                   strongSelf.started = YES;
                   [strongSelf startHostIfNeeded];
                   [strongSelf startChildWithPath:nil];
                 });
}

- (void)application:(NSApplication *)sender openURLs:(NSArray<NSURL *> *)urls {
  NSMutableArray<NSString *> *paths = [NSMutableArray array];
  for (NSURL *url in urls) {
    if (url.isFileURL && url.path.length > 0) [paths addObject:url.path];
  }
  [self queueOpenPaths:paths];
}

- (BOOL)applicationShouldHandleReopen:(NSApplication *)sender
                    hasVisibleWindows:(BOOL)flag {
  (void)sender;
  (void)flag;
  if (!self.started) {
    self.started = YES;
    [self startHostIfNeeded];
    [self startChildWithPath:nil];
  } else if (self.children.count == 0) {
    [self startChildWithPath:nil];
  }
  return YES;
}

- (void)applicationWillTerminate:(NSNotification *)notification {
  (void)notification;
  for (NSTask *child in [self.children copy]) {
    if (child.running) [child terminate];
  }
  NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:1.0];
  BOOL anyRunning = YES;
  while (anyRunning && deadline.timeIntervalSinceNow > 0) {
    anyRunning = NO;
    for (NSTask *child in self.children) {
      if (child.running) {
        anyRunning = YES;
        break;
      }
    }
    if (anyRunning) usleep(20000);
  }
  [self stopOwnedHost];
}

@end

int main(int argc, const char *argv[]) {
  (void)argc;
  (void)argv;
  @autoreleasepool {
    NSApplication *app = [NSApplication sharedApplication];
    [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
    DarumaLauncher *delegate = [[DarumaLauncher alloc] init];
    app.delegate = delegate;
    [app run];
  }
  return 0;
}
