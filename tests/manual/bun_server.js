import { serve } from "bun";
import { readFile, rm, writeFile } from "node:fs/promises";

const port = 3000;
const encoder = new TextEncoder();
const dataFile = "tests/filesystem/data.txt";
const tempFile = (name) => `tests/filesystem/${name}`;

async function readFiles() {
    const random = `${Math.random()}-${Math.random()}-${new Date().getTime()}`;
    const output = tempFile(`data-bun-${random}.txt`);
    const content = await readFile(dataFile, { encoding: "utf8" });

    await writeFile(output, content);

    await rm(output);
}

serve({
    port,
    async fetch(request) {
        // stream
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
                    controller.enqueue(encoder.encode(`Hello, World! ${i}\n`.repeat(5)));
                }

                controller.close();
            },
            cancel() { },
        });

        return new Response(body, {
            headers: { "Content-Type": "application/octet-stream" },
        });
    },
});

console.log(`Server running at http://localhost:${port}`);
