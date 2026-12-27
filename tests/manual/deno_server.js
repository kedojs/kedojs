const encoder = new TextEncoder();
const dataFile = "tests/filesystem/data.txt";
const tempFile = (name) => `tests/filesystem/${name}`;

async function readFiles() {
    const random = `${Math.random()}-${Math.random()}-${new Date().getTime()}`;
    const output = tempFile(`data-${random}.txt`);
    const content = await Deno.readTextFile(dataFile);
    await Deno.writeTextFile(output, content);
    await Deno.remove(output);
}

async function testServerListen() {
    // Test 1: Passing URLSearchParams as the body
    Deno.serve(
        {
            hostname: "0.0.0.0",
            port: 8000,
        },
        async (_req) => {
            // const body = "Hello, World!\n";
            // await readFiles();
            const body = new ReadableStream({
                type: "bytes",
                start(controller) {
                    controller.enqueue(encoder.encode("Hello, World! 1\n"));
                    controller.enqueue(encoder.encode("Hello, World! 2\n"));
                },
                async pull(controller) {
                    controller.enqueue(encoder.encode("Hello, World! 4\n"));
                    // enqueue more data more then 64kb
                    for (let i = 0; i < 160; i++) {
                        controller.enqueue(
                            encoder.encode(`Hello, World! ${i}\n`.repeat(5)),
                        );
                    }

                    controller.close();
                },
                cancel() {},
            });
            // body.pipeThrough(new TextEncoderStream())
            let response = new Response(body, {
                headers: { "Content-Type": "application/octet-stream" },
            });
            // response.text();
            return response;
        },
    );
    // Deno.serve(
    //   {
    //     onListen({ port, hostname }) {
    //       console.log(`Server started at ${hostname}:${port}`);
    //     },
    //   },
    //   (_req) => new Response("Hello, world"),
    // );
}

// Execute tests
async function runTests() {
    console.log("Running tests...");
    try {
        await testServerListen();
        console.log("testRequestArgs passed");

        console.log("All tests passed");
    } catch (err) {
        console.error(err.message);
    }
}

await runTests();
