const controller = new AbortController();
const requests = 100;

const listenInfo = await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
        controller.abort();
        reject(new Error("timed out waiting for local benchmark server"));
    }, 3000);

    Kedo.serve({
        hostname: "127.0.0.1",
        port: 0,
        signal: controller.signal,
        handler(request) {
            return new Response(`ok:${request.method}`, {
                headers: { "content-type": "text/plain" },
            });
        },
        onListen(info) {
            clearTimeout(timeout);
            resolve(info);
        },
        onError(error) {
            return new Response(String(error?.message ?? error), {
                status: 500,
            });
        },
    });
});

let statusTotal = 0;
let bodyBytes = 0;
const url = `http://${listenInfo.hostname}:${listenInfo.port}/benchmark`;

try {
    for (let index = 0; index < requests; index++) {
        const response = await fetch(url);
        statusTotal += response.status;
        bodyBytes += (await response.text()).length;
    }
} finally {
    controller.abort();
}

if (statusTotal !== requests * 200 || bodyBytes !== requests * 6) {
    throw new Error(
        `unexpected fetch-local result: status=${statusTotal} bytes=${bodyBytes}`,
    );
}
