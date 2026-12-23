// Creates a private directory for disposable output and returns its path.
// The parent is COPIED_MD_SCRATCH_DIR, then `git config copied-md.scratchDir`, then the system temporary directory.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, realpathSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, isAbsolute, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(import.meta.url);

function gitSetting() {
  try {
    return execFileSync('git', ['config', '--type=path', '--get', 'copied-md.scratchDir'], {
      cwd: dirname(script),
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'inherit'],
    }).trim();
  } catch (error) {
    // Git exits with 1 when the setting is absent.
    if (error.code === 'ENOENT' || error.status === 1) return '';
    throw error;
  }
}

export function createScratchDir(name) {
  const configured = process.env.COPIED_MD_SCRATCH_DIR || gitSetting();
  // A missing directory can mean an unmounted drive, so report it instead of creating it or writing elsewhere.
  if (
    configured &&
    !(isAbsolute(configured) && statSync(configured, { throwIfNoEntry: false })?.isDirectory())
  ) {
    throw new Error(
      `The scratch directory "${configured}" is unavailable. Mount or create it, or change COPIED_MD_SCRATCH_DIR or git config copied-md.scratchDir to an existing absolute path.`,
    );
  }
  return mkdtempSync(resolve(realpathSync(configured || tmpdir()), `copied-md-${name}-`));
}

if (process.argv[1] && realpathSync(process.argv[1]) === script) {
  try {
    console.log(createScratchDir(process.argv[2] ?? 'run'));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
