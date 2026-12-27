const dataFile = "tests/filesystem/data.txt";
const tempFile = (i) => `tests/filesystem/data-kedo-${i}.txt`;

for (let i = 0; i < 4000; i++) {
  const output = tempFile(i);
  const content = Kedo.readFileSync(dataFile);

  Kedo.writeFileSync(output, content);

  Kedo.removeSync(output);
}

console.log("Multiple ReadFileSync test passed.\n");
