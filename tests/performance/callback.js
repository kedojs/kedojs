const encoder = new TextEncoder();
const decoder = new TextDecoder();
let total = 0;

for (let iteration = 0; iteration < 10000; iteration++) {
    const bytes = encoder.encode(`kedo-callback-${iteration % 128}`);
    total += bytes.byteLength;

    if (iteration % 2500 === 0) {
        total += decoder.decode(bytes).length;
    }
}

if (total !== 161456) {
    throw new Error(`unexpected callback checksum: ${total}`);
}
