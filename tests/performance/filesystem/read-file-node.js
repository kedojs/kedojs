const { readFileSync, writeFileSync, rmSync } = require("node:fs");
const dataFile = "tests/filesystem/data.txt";
const tempFile = (i) => `tests/filesystem/data-${i}.txt`;

for (let i = 0; i < 4000; i++) {
  const output = tempFile(i);
  const content = readFileSync(dataFile, {
    encoding: "utf8",
  });

  writeFileSync(output, content);

  rmSync(output);
}

console.log("Multiple ReadFileSync test passed.\n");
