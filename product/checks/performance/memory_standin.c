// Headless footprint stand-in. The control drives the same executable
// as either a parent/worker tree or a private application-scoped XPC service.
#include <assert.h>
#include <libproc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <xpc/xpc.h>

#define MIB (1024 * 1024)
#define ALLOCATION (64 * MIB)

static void *allocate(size_t size) {
    void *pages = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    assert(pages != MAP_FAILED);
    memset(pages, 1, size);
    return pages;
}

#ifdef SERVICE
static void serve(xpc_connection_t peer) {
    xpc_connection_set_event_handler(peer, ^(xpc_object_t event) {
        static void *pages;
        if (xpc_get_type(event) != XPC_TYPE_DICTIONARY) _exit(0);
        if (xpc_dictionary_get_bool(event, "hold")) pages = allocate(ALLOCATION);
        else if (pages) {
            assert(munmap(pages, ALLOCATION) == 0);
            pages = NULL;
        }
        xpc_object_t reply = xpc_dictionary_create_reply(event);
        xpc_dictionary_set_int64(reply, "pid", getpid());
        xpc_dictionary_set_int64(reply, "parent", getppid());
        xpc_connection_send_message(peer, reply);
        xpc_release(reply);
    });
    xpc_connection_resume(peer);
}

int main(void) {
    alarm(20);
    xpc_main(serve);
}
#else
static long long now(void) {
    return clock_gettime_nsec_np(CLOCK_REALTIME) / 1000000;
}

// Independent of the sampler's ctypes offsets. The controller can check
// the short allocations even when there was no census while they lived.
static uint64_t maximum(pid_t pid) {
    struct rusage_info_v4 info;
    assert(proc_pid_rusage(pid, RUSAGE_INFO_V4, (rusage_info_t *)&info) == 0);
    return info.ri_lifetime_max_phys_footprint;
}

static void reap(pid_t pid) {
    int status;
    assert(waitpid(pid, &status, 0) == pid && WIFEXITED(status) && WEXITSTATUS(status) == 0);
}

// Keep each allocation live until explicitly released, including both
// sides of a short overlap. Only the control gets these times and PIDs.
static pid_t helper(int *release, int bytes) {
    int ready[2], done[2];
    assert(pipe(ready) == 0 && pipe(done) == 0);
    pid_t pid = fork();
    assert(pid >= 0);
    if (!pid) {
        alarm(10);
        close(done[1]);
        close(ready[0]);
        if (bytes) allocate(bytes);
        assert(write(ready[1], "!", 1) == 1);
        char token;
        assert(read(done[0], &token, 1) == 1);
        _exit(0);
    }
    close(ready[1]);
    close(done[0]);
    char token;
    assert(read(ready[0], &token, 1) == 1);
    close(ready[0]);
    *release = done[1];
    return pid;
}

static void finish(pid_t pid, int release) {
    assert(write(release, "!", 1) == 1);
    close(release);
    reap(pid);
}

static void transient(const char *mode, int bytes) {
    long long begin = now();
    int first, second;
    pid_t one = helper(&first, bytes);
    pid_t two = !strcmp(mode, "overlap") ? helper(&second, bytes) : 0;
    usleep(2000);
    long long held = now();
    uint64_t high = maximum(one) + (two ? maximum(two) : 0);
    usleep(3000);
    finish(one, first);
    if (two) finish(two, second);
    printf("%lld %lld %lld %d %d %llu\n", begin, held, now(), one, two, high);
}

static void xpc_trial(void) {
    int release;
    pid_t worker = helper(&release, 0);
    xpc_connection_t service = xpc_connection_create("org.swbpipe.memory-control", NULL);
    xpc_connection_set_event_handler(service, ^(xpc_object_t event) { (void)event; });
    xpc_connection_resume(service);
    for (int i = 0; i < 3; i++) {
        xpc_object_t request = xpc_dictionary_create(NULL, NULL, 0);
        xpc_dictionary_set_bool(request, "hold", i == 1);
        xpc_object_t reply = xpc_connection_send_message_with_reply_sync(service, request);
        assert(xpc_get_type(reply) == XPC_TYPE_DICTIONARY);
        printf("%d %lld %lld\n", worker, xpc_dictionary_get_int64(reply, "pid"),
               xpc_dictionary_get_int64(reply, "parent"));
        xpc_release(reply);
        xpc_release(request);
        if (getchar() == EOF) break;
    }
    xpc_connection_cancel(service);
    finish(worker, release);
}

int main(int argc, char **argv) {
    alarm(20);
    setbuf(stdout, NULL);
    assert(argc == 2);
    const char *mode = argv[1];
    if (!strcmp(mode, "service")) {
        xpc_trial();
        return 0;
    }
    int depth = !strcmp(mode, "grandchild") ? 2 : 1;
    for (int i = 0; i < depth; i++) {
        pid_t pid = fork();
        assert(pid >= 0);
        if (pid) {
            reap(pid);
            return 0;
        }
        alarm(20);
    }

    void *pages = NULL;
    FILE *file = NULL;
    printf("%d\n", getpid());
    int command;
    while ((command = getchar()) != EOF) {
        if (!strcmp(mode, "short") || !strcmp(mode, "request") || !strcmp(mode, "overlap")) {
            transient(mode, command == '+' ? 8 * MIB : 0);
            continue;
        }
        if (!strcmp(mode, "brief")) {
            long long begin = now();
            if (command == '+') pages = allocate(8 * MIB);
            usleep(3000);
            if (command == '+') assert(munmap(pages, 8 * MIB) == 0);
            printf("%lld %lld %llu\n", begin, now(), maximum(getpid()));
            continue;
        }
        if (command == '-') {
            assert(munmap(pages, ALLOCATION) == 0);
            if (file) fclose(file);
        } else if (!strcmp(mode, "mapped")) {
            file = tmpfile();
            assert(file && ftruncate(fileno(file), ALLOCATION) == 0);
            pages = mmap(NULL, ALLOCATION, PROT_READ, MAP_PRIVATE, fileno(file), 0);
            assert(pages != MAP_FAILED);
            for (int i = 0; i < ALLOCATION; i += 4096) (void)((volatile char *)pages)[i];
        } else {
            pages = allocate(ALLOCATION);
        }
        printf("%d\n", getpid());
    }
    return 0;
}
#endif
