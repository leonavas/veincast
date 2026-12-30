#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#define MAX_FD 65536
#define BUF 16384

struct conn {
    char in[BUF];
    int len;
    int fd;
    unsigned gen;
};

struct pending {
    uint64_t due;
    struct conn *c;
    unsigned gen;
    char path[64];
};

static int port = 8080, threads = 4;
static uint64_t delay_ns;
static atomic_ulong served, accepted;
static char *big;
static int big_len;

static uint64_t now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000000000ull + t.tv_nsec;
}

static void put(int fd, const char *p, size_t n) {
    while (n) {
        ssize_t w = send(fd, p, n, MSG_NOSIGNAL);
        if (w < 0) {
            if (errno != EAGAIN) return;
            usleep(50);
            continue;
        }
        p += w;
        n -= w;
    }
}

static int respond(struct conn *c, const char *path) {
    static const char hello[] = "HTTP/1.1 200 OK\r\nContent-Length: 13\r\nContent-Type: text/plain\r\n\r\nHello, World!";
    static const char chunked[] =
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"
        "5\r\nHello\r\nA;ext=\"x\"\r\n, chunked!\r\n0\r\nX-Trailer: 1\r\n\r\n";
    if (!strcmp(path, "/")) {
        put(c->fd, hello, sizeof hello - 1);
    } else if (!strcmp(path, "/chunked")) {
        put(c->fd, chunked, sizeof chunked - 1);
    } else if (!strcmp(path, "/frag")) {
        for (size_t i = 0; i < sizeof chunked - 1; i++) put(c->fd, chunked + i, 1);
    } else if (!strcmp(path, "/close")) {
        static const char r[] = "HTTP/1.1 200 OK\r\n\r\nuntil close";
        put(c->fd, r, sizeof r - 1);
        return 1;
    } else if (!strcmp(path, "/connclose")) {
        static const char r[] = "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok";
        put(c->fd, r, sizeof r - 1);
        return 1;
    } else if (!strcmp(path, "/cut")) {
        static const char r[] = "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nshort";
        put(c->fd, r, sizeof r - 1);
        return 1;
    } else if (!strcmp(path, "/big")) {
        put(c->fd, big, big_len);
    } else if (!strncmp(path, "/status/", 8)) {
        char r[128];
        int code = atoi(path + 8);
        int n = code == 204 || code == 304
            ? snprintf(r, sizeof r, "HTTP/1.1 %d X\r\n\r\n", code)
            : snprintf(r, sizeof r, "HTTP/1.1 %d X\r\nContent-Length: 1\r\n\r\nx", code);
        put(c->fd, r, n);
    } else if (!strcmp(path, "/hang")) {
        return 0;
    }
    return 0;
}

static void *worker(void *arg) {
    (void)arg;
    int one = 1, ls = socket(AF_INET, SOCK_STREAM | SOCK_NONBLOCK, 0), ep = epoll_create1(0);
    setsockopt(ls, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    setsockopt(ls, SOL_SOCKET, SO_REUSEPORT, &one, sizeof one);
    struct sockaddr_in a = {.sin_family = AF_INET, .sin_port = htons(port), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    if (bind(ls, (void *)&a, sizeof a) || listen(ls, 4096)) {
        perror("bind");
        exit(1);
    }
    struct epoll_event ev = {.events = EPOLLIN, .data.ptr = NULL}, evs[256];
    epoll_ctl(ep, EPOLL_CTL_ADD, ls, &ev);
    size_t cap = 1 << 17, head = 0, tail = 0;
    struct pending *q = delay_ns ? malloc(cap * sizeof *q) : NULL;

    for (;;) {
        struct timespec ts, *tp = NULL;
        if (delay_ns && head != tail) {
            uint64_t now = now_ns(), due = q[head % cap].due;
            uint64_t left = due > now ? due - now : 0;
            ts = (struct timespec){left / 1000000000ull, left % 1000000000ull};
            tp = &ts;
        }
        int n = epoll_pwait2(ep, evs, 256, tp, NULL);
        for (int i = 0; i < n; i++) {
            struct conn *c = evs[i].data.ptr;
            if (!c) {
                int fd;
                while ((fd = accept4(ls, NULL, NULL, SOCK_NONBLOCK)) >= 0) {
                    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
                    c = calloc(1, sizeof *c);
                    c->fd = fd;
                    ev.events = EPOLLIN;
                    ev.data.ptr = c;
                    epoll_ctl(ep, EPOLL_CTL_ADD, fd, &ev);
                    atomic_fetch_add(&accepted, 1);
                }
                continue;
            }
            ssize_t r = recv(c->fd, c->in + c->len, BUF - 1 - c->len, 0);
            if (r < 0 && errno == EAGAIN) continue;
            if (r <= 0) {
                close(c->fd);
                c->fd = -1;
                c->gen++;
                continue;
            }
            c->len += r;
            c->in[c->len] = 0;
            char *end;
            while (c->fd >= 0 && (end = strstr(c->in, "\r\n\r\n"))) {
                char path[64] = "/";
                sscanf(c->in, "%*s %63s", path);
                int used = end + 4 - c->in;
                memmove(c->in, c->in + used, c->len - used + 1);
                c->len -= used;
                if (!strcmp(path, "/stats")) {
                    char b[128], o[256];
                    int m = snprintf(b, sizeof b, "%lu %lu\n", atomic_load(&served), atomic_load(&accepted));
                    m = snprintf(o, sizeof o, "HTTP/1.1 200 OK\r\nContent-Length: %d\r\n\r\n%s", m, b);
                    put(c->fd, o, m);
                    continue;
                }
                atomic_fetch_add_explicit(&served, 1, memory_order_relaxed);
                if (delay_ns) {
                    struct pending *p = &q[tail++ % cap];
                    p->due = now_ns() + delay_ns;
                    p->c = c;
                    p->gen = c->gen;
                    strcpy(p->path, path);
                } else if (respond(c, path)) {
                    close(c->fd);
                    c->fd = -1;
                    c->gen++;
                }
            }
        }
        while (delay_ns && head != tail && q[head % cap].due <= now_ns()) {
            struct pending *p = &q[head++ % cap];
            if (p->c->fd >= 0 && p->c->gen == p->gen && respond(p->c, p->path)) {
                close(p->c->fd);
                p->c->fd = -1;
                p->c->gen++;
            }
        }
    }
}

int main(int argc, char **argv) {
    int o;
    while ((o = getopt(argc, argv, "p:t:d:")) != -1) {
        if (o == 'p') port = atoi(optarg);
        if (o == 't') threads = atoi(optarg);
        if (o == 'd') delay_ns = (uint64_t)(atof(optarg) * 1e6);
    }
    signal(SIGPIPE, SIG_IGN);
    big = malloc(200000);
    big_len = sprintf(big, "HTTP/1.1 200 OK\r\nContent-Length: 102400\r\n\r\n");
    memset(big + big_len, 'x', 102400);
    big_len += 102400;
    pthread_t t;
    for (int i = 0; i < threads; i++) pthread_create(&t, NULL, worker, NULL);
    pthread_join(t, NULL);
}
