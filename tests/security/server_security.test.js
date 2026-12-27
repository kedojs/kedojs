import { describe, expect, test } from "@kedo/test";
import { Response, serve } from "@kedo/web";

function handler(request) {
    return new Response(request.url);
}

function listenOnce(options = {}) {
    const controller = new AbortController();

    return new Promise((resolve, reject) => {
        const timeout = setTimeout(() => {
            controller.abort();
            reject(new Error("Timed out waiting for Kedo.serve onListen"));
        }, 3000);

        try {
            serve({
                ...options,
                signal: controller.signal,
                handler,
                onListen(info) {
                    clearTimeout(timeout);
                    controller.abort();
                    resolve(info);
                },
                onError(error) {
                    return new Response(String(error?.message ?? error), {
                        status: 500,
                    });
                },
            });
        } catch (error) {
            clearTimeout(timeout);
            controller.abort();
            reject(error);
        }
    });
}

describe("Kedo.serve security defaults", () => {
    test("defaults to loopback binding", async () => {
        const info = await listenOnce({ port: 0 });

        expect(info.hostname).toBe("127.0.0.1");
        expect(Number.isInteger(info.port)).toBeTruthy();
    });

    test("public binding requires an explicit hostname", async () => {
        const info = await listenOnce({ hostname: "0.0.0.0", port: 0 });

        expect(info.hostname).toBe("0.0.0.0");
        expect(Number.isInteger(info.port)).toBeTruthy();
    });

    test("rejects incomplete TLS fields before server startup", () => {
        expect(() => {
            serve({
                handler,
                key: "-----BEGIN PRIVATE KEY-----\nkey\n-----END PRIVATE KEY-----",
            });
        }).toThrow(/Both TLS key and certificate are required/);

        expect(() => {
            serve(handler, {
                cert: "-----BEGIN CERTIFICATE-----\ncert\n-----END CERTIFICATE-----",
            });
        }).toThrow(/Both TLS key and certificate are required/);
    });

    test("rejects unsupported or empty TLS material before server startup", () => {
        expect(() => {
            serve({
                handler,
                keyFormat: "der",
                key: "der-key",
                cert: "der-cert",
            });
        }).toThrow(/PEM key\/cert strings only/);

        expect(() => {
            serve({
                handler,
                key: "",
                cert: "",
            });
        }).toThrow(/non-empty PEM strings/);
    });
});
