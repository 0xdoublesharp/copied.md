import { resolveTarget, targets, type CopyTarget } from '@0xdoublesharp/copied-md-converters';

export type FormatVisibility = Partial<Record<CopyTarget, boolean>>;

type Format = (typeof targets)[number] & { enabledByDefault?: boolean };

export function visibleFormats(visibility: FormatVisibility = {}) {
  const visible = targets.filter(
    (format: Format) => visibility[format.id] ?? format.enabledByDefault !== false,
  );
  return visible.length ? visible : targets.filter(({ id }) => id === 'rich-text');
}

export function preferredFormat(visibility: FormatVisibility = {}, ...preferences: unknown[]) {
  const formats = visibleFormats(visibility);
  for (const preference of preferences) {
    if (typeof preference !== 'string') continue;
    const target = resolveTarget(preference);
    if (target && formats.some(({ id }) => id === target)) return target;
  }
  return formats[0].id;
}

const webTargets = new Map<string, CopyTarget>([
  ['app.slack.com', 'slack-paste'],
  ['mail.google.com', 'rich-text'],
  ['docs.google.com', 'rich-text'],
  ['outlook.office.com', 'rich-text'],
  ['outlook.live.com', 'rich-text'],
  ['outlook.office365.com', 'rich-text'],
  ['outlook.cloud.microsoft', 'rich-text'],
  ['discord.com', 'discord'],
  ['ptb.discord.com', 'discord'],
  ['canary.discord.com', 'discord'],
  ['www.reddit.com', 'reddit'],
  ['reddit.com', 'reddit'],
  ['old.reddit.com', 'reddit'],
  ['web.telegram.org', 'telegram'],
  ['web.whatsapp.com', 'whatsapp'],
  ['teams.microsoft.com', 'teams'],
  ['teams.cloud.microsoft', 'teams'],
  ['teams.live.com', 'teams'],
  ['x.com', 'twitter'],
  ['www.facebook.com', 'facebook'],
]);

/** Use only the temporary activeTab grant. Never save the address or use path matches. */
export function webAppTarget(address?: string) {
  if (!address) return undefined;
  try {
    const url = new URL(address);
    return url.protocol === 'https:' ? webTargets.get(url.hostname) : undefined;
  } catch {
    return undefined;
  }
}
