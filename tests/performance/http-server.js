const responseBody = "ok:http-server\n";

Kedo.serve({
    hostname: "127.0.0.1",
    port: 0,
    handler(_request) {
        return new Response(responseBody, {
            headers: {
                "content-type": "text/plain",
                "x-kedo-benchmark": "http-server",
            },
        });
    },
    onListen(info) {
        console.log(
            `KEDO_HTTP_BENCH_READY http://${info.hostname}:${info.port}/benchmark`,
        );
    },
    onError(error) {
        return new Response(String(error?.message ?? error), {
            status: 500,
            headers: { "content-type": "text/plain" },
        });
    },
});
