const dataFile = "tests/filesystem/data.txt";
const tempFile = (i) => `tests/filesystem/data-kedo-${i}.txt`;

async function readFiles(i) {
  const output = tempFile(i);
  const content = await Kedo.readFile(dataFile);
  await Kedo.writeFile(output, content);
  await Kedo.remove(output, false);
}

const promises = [];
for (let i = 0; i < 8000; i++) {
  promises.push(readFiles(i));
}

const result = await Promise.all(promises);
console.log("Multiple ReadFileSync test passed.\n");
