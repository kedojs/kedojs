const dataFile = "tests/filesystem/data.txt";
const tempFile = (i) => `tests/filesystem/data-${i}.txt`;

for (let i = 0; i < 4000; i++) {
  const output = tempFile(i);
  const content = Deno.readTextFileSync(dataFile);

  Deno.writeTextFileSync(output, content);

  Deno.removeSync(output);
}

console.log("Multiple ReadFileSync test passed.\n");
