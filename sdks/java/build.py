"""Compile, test and package the Java SDK using only Python stdlib and JDK 17+."""

from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import zipfile


SDK = Path(__file__).resolve().parent
ROOT = SDK.parents[1]
BUILD = SDK / "build"
PACKAGE = "io.github.gabrielrelvas.minutecounters"
JAR = BUILD / "minute-counters-0.1.0.jar"


def run(command):
    subprocess.run([str(value) for value in command], check=True, cwd=ROOT)


def main():
    for executable in ("javac", "java", "jar"):
        if not shutil.which(executable):
            raise SystemExit(f"JDK 17+ tool is required on PATH: {executable}")
    BUILD.mkdir(parents=True, exist_ok=True)
    if not BUILD.resolve().is_relative_to(SDK.resolve()):
        raise SystemExit("SDK build directory must stay inside its workspace")
    main_sources = sorted((SDK / "src/main/java").rglob("*.java"))
    test_sources = sorted((SDK / "src/test/java").rglob("*.java"))
    if not main_sources or not test_sources:
        raise SystemExit("SDK source and test files are required")
    with tempfile.TemporaryDirectory(prefix="java-sdk-", dir=BUILD) as temporary:
        temporary = Path(temporary)
        classes = temporary / "classes"
        tests = temporary / "tests"
        examples = temporary / "examples"
        for directory in (classes, tests, examples):
            directory.mkdir()
        compiler = ["javac", "--release", "17", "-encoding", "UTF-8", "-Xlint:all", "-Werror"]
        run([*compiler, "-d", classes, *main_sources])
        run([*compiler, "-cp", classes, "-d", tests, *test_sources])
        run(["java", "-cp", os.pathsep.join(map(str, (classes, tests))),
             f"{PACKAGE}.ConformanceTest", ROOT / "contracts/aggregation/v1/cases.tsv"])

        metadata = classes / "META-INF"
        metadata.mkdir()
        shutil.copyfile(ROOT / "LICENSE", metadata / "LICENSE")
        manifest = temporary / "MANIFEST.MF"
        manifest.write_text(
            "Manifest-Version: 1.0\n"
            "Implementation-Title: Minute Counters\n"
            "Implementation-Version: 0.1.0\n"
            "Automatic-Module-Name: io.github.gabrielrelvas.minutecounters\n\n",
            encoding="utf-8",
        )
        run(["jar", "--create", "--file", JAR, "--manifest", manifest, "-C", classes, "."])
        with zipfile.ZipFile(JAR) as archive:
            files = {name for name in archive.namelist() if not name.endswith("/")}
            expected = {
                "META-INF/MANIFEST.MF", "META-INF/LICENSE",
                *[item.relative_to(classes).as_posix() for item in classes.rglob("*.class")],
            }
            if files != expected or any("ConformanceTest" in name or name.endswith(".java") for name in files):
                raise SystemExit("Unexpected files in SDK jar")
            if archive.read("META-INF/LICENSE") != (ROOT / "LICENSE").read_bytes():
                raise SystemExit("SDK jar licence does not match the repository licence")

        run([*compiler, "-cp", JAR, "-d", examples, SDK / "examples/AggregateExample.java"])
        run(["java", "-cp", os.pathsep.join(map(str, (JAR, examples))), "AggregateExample"])
        print(f"PASS Java jar packaging and external example: {JAR.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
