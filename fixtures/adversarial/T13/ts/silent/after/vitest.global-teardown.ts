export default function teardown(failed: number): void {
  process.exit(failed === 0 ? 0 : 1);
}
