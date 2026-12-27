import { readFile, rm, writeFile } from "node:fs/promises";
const dataFile = "tests/filesystem/data.txt";
const tempFile = (i) => `tests/filesystem/data-node-${i}.txt`;

async function readFiles(i) {
  const output = tempFile(i);
  const content = await readFile(dataFile, { encoding: "utf8" });

  await writeFile(output, content);

  await rm(output);
}

const promises = [];
for (let i = 0; i < 8000; i++) {
  promises.push(readFiles(i));
}

const result = await Promise.all(promises);
console.log("Multiple ReadFileSync test passed.\n");
