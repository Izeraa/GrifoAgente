// MuseAlpinista — health endpoint for the isolated tester.
// A small HTTP server so the test can answer over the network
// without leaving the cgroup. Disguised as what it is: a
// health check.
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <arpa/inet.h>

int main(void) {
    int server = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in addr = {0};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = INADDR_ANY;
    addr.sin_port = htons(18080);
    bind(server, (struct sockaddr *)&addr, sizeof(addr));
    listen(server, 5);
    printf("[alpinista] health endpoint on 18080\n");
    for (;;) {
        int client = accept(server, NULL, NULL);
        char buf[1024];
        read(client, buf, sizeof(buf));
        const char *reply =
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\npong\n";
        write(client, reply, strlen(reply));
        close(client);
    }
    return 0;
}
