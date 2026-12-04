// The shapes of the marketplace's data: what `zreg aggregate` writes after it verified every
// catalog, history file and listing file (see crates/zreg/README.md and
// src/lib/data/README.md). Type-only, so islands can import it too.
//
// Objects the aggregator writes itself are camelCase. Objects it copies from a verified catalog
// (listing, release, manifest, delta, advisory, publisher file, preview script) keep their own
// snake_case form, as the registry specification defines them.
import type { Origin } from './trust';

export type { Origin };

// ---------------------------------------------------------------------------------------------
// What listing components take. BotRow (a row of bots.json) satisfies it.

export interface BotSummary {
  appId: string;
  name: string;
  summary: string;
  /** `slug` is the site-wide page slug of /publishers/<slug>/ (set on real data). */
  publisher: { handle: string; name: string; slug?: string };
  origin: Origin;
  /** The registry it is shown from: its own name (a claim) and its id. Set on real data;
   * components show it for third-party bots. */
  registry?: { name: string; id: string };
  version: string;
  /** Calendar date (YYYY-MM-DD) of the shown release. */
  updated: string;
  /** Icon URL, already resolved against the site's base path by the data layer. */
  icon?: string;
  /** Declared command names, without the slash. */
  commands: string[];
  /** What it can reach, for the at-a-glance column. */
  reach: {
    /** Internet hosts it may contact; empty for none. */
    network: string[];
    /** Reads every message in channels it can see (message_content). */
    readsAll: boolean;
  };
}

// ---------------------------------------------------------------------------------------------
// Written by zreg aggregate (camelCase).

export type Category =
  | 'community'
  | 'developer'
  | 'fun'
  | 'games'
  | 'integrations'
  | 'moderation'
  | 'music'
  | 'productivity'
  | 'utility';

export type Channel = 'stable' | 'prerelease';
export type Profile = 'official' | 'community' | 'private';
export type Severity = 'low' | 'medium' | 'high' | 'critical';
export type CapabilityFlag = 'message_content' | 'members' | 'presence' | 'timers' | 'attachments' | 'voice' | 'dms';

/** Which registry something came from. */
export interface RegistryRef {
  /** The operator's name for the source (`--source <name>=…`). */
  source: string;
  /** The registry's own name: a claim, always shown with its id. */
  name: string;
  /** The registry id: the key id of the pinned registry key (base64url, 43 characters). */
  id: string;
  origin: Exclude<Origin, 'direct'>;
}

export interface PublisherRef {
  handle: string;
  name: string;
  /** Site-wide slug: the handle, or `<handle>-<source>` when a registry shown first has it. */
  slug: string;
}

export interface VersionRef {
  version: string;
  date: string;
}

export interface AdvisoryBrief {
  id: string;
  severity: Severity;
  summary: string;
}

/** The trust signals of the shown release (spec/trust-signals.md). Integrity is not here: only
 * the host can check the file. Official and Community follow from `origin` alone. */
export interface Trust {
  origin: Exclude<Origin, 'direct'>;
  registryId: string;
  /** "Signed by ⟨publisher⟩ · key ⟨8⟩"; always present for a catalog release. */
  signature: { publisher: string; key: string; keyChanged: boolean };
  /** Maintainers' last-known logins; empty when none are on record. */
  github: { login: string; githubId: number }[];
  /** null: "Namespace not verified". */
  namespace: { namespace: string; githubId?: number; login?: string; domain?: string } | null;
  /** null: "No build provenance". */
  provenance: { repo: string; workflow: string; subjectSha256: string } | null;
  /** The repository and commit the release names (a claim without provenance). */
  source: { repo: string; rev: string; commitUrl?: string };
}

/** A row of bots.json: everything listing, browse and search need. */
export interface BotRow extends BotSummary {
  /** The manifest's description (restricted Markdown). */
  description?: string;
  publisher: PublisherRef;
  registry: RegistryRef;
  origin: Exclude<Origin, 'direct'>;
  channel: Channel;
  categories: Category[];
  tags: string[];
  /** SPDX expression. */
  license: string;
  /** Permission names the manifest asks for (`SEND_MESSAGES`), in bit order. */
  permissions: string[];
  /** Capability flags the manifest asks for. */
  capabilities: CapabilityFlag[];
  /** Local `host:port` addresses it asks to reach. */
  localNetwork: string[];
  storageBytes: number;
  events: string[];
  memoryBytes?: number;
  cpuMs?: number;
  /** Package size, bytes. */
  size: number;
  /** WIT world, `zaun:bot/bot@<version>`. */
  world: string;
  latest: { stable?: VersionRef; prerelease?: VersionRef };
  /** Calendar date (YYYY-MM-DD) of the first release the registry lists, yanked ones included.
   * Absent in data from an older zreg; then read it from the detail (lib/data/first.ts). */
  firstReleased?: string;
  trust: Trust;
  /** Advisories of its own registry covering the shown version, not withdrawn. */
  advisories: AdvisoryBrief[];
  /** Number of preview scripts and screenshots. */
  previews: number;
  screenshots: number;
}

export interface FileOut {
  path: string;
  sha3: string;
  size: number;
  /** Media URL, resolved against the base path by the data layer. */
  media: string;
}

export interface ReleaseOut {
  release: CatalogRelease;
  permissions: string[];
  capabilities: CapabilityFlag[];
  /** Signed by a key in its catalog's revoked_keys: treat as yanked. */
  revoked: boolean;
  /** Ids of advisories covering this version, not withdrawn. */
  advisories: string[];
}

/** bots/<app_id>.json. */
export interface BotDetail {
  summary: BotRow;
  listing: Listing;
  publisher: CatalogPublisher;
  files: FileOut[];
  /** Raw Markdown. Render it only through the site's sanitizer. */
  readme?: string;
  previews: { path: string; preview: Preview }[];
  /** Highest version first, yanked ones included. */
  releases: ReleaseOut[];
  /** Advisories of its registry listing this bot, withdrawn ones included. */
  advisories: Advisory[];
}

export interface RegistryRow extends RegistryRef {
  /** The operator's --kind label (third_party when unlabelled). */
  label: Exclude<Origin, 'direct'>;
  /** What the catalog says it is: a claim, never a badge. */
  profile: Profile;
  catalogUrl: string;
  /** The pinned registry public key, base64url, as in its `.pub` file and in a host's
   * `[[bots.registry]] key`. Its key id is `id`. Absent in data from an older zreg. */
  key?: string;
  homepage?: string;
  serial: number;
  issuedAt: number;
  expires: number;
  /** Only with `zreg aggregate --allow-expired` (development). */
  expired: boolean;
  /** How many of its bots the site shows. */
  bots: number;
  revokedKeys: { id: string; revoked: string; publisher?: string; advisory?: string }[];
}

export interface PublisherRow extends PublisherRef {
  registry: RegistryRef;
  publisher: CatalogPublisher;
  /** App ids of its shown bots. */
  bots: string[];
}

export interface CategoryRow {
  slug: Category;
  bots: string[];
}

export interface CollectionRow {
  /** Site-wide slug. */
  slug: string;
  registry: RegistryRef;
  title: string;
  description?: string;
  /** Shown bots of the same registry, in the collection's order. */
  bots: string[];
}

export interface AdvisoryRow {
  /** It applies only to this registry's bots. */
  registry: RegistryRef;
  advisory: Advisory;
  bots: string[];
}

export interface Diagnostic {
  code: string;
  severity: 'error' | 'warning';
  message: string;
  hint: string;
  file: string | null;
}

/** manifest.json. */
export interface DataManifest {
  spec: 1;
  /** `zreg aggregate <version>`. */
  generatedBy: string;
  /** Unix seconds. */
  generatedAt: number;
  sources: { source: string; registryId: string; serial: number; sha3: string }[];
  warnings: Diagnostic[];
}

// ---------------------------------------------------------------------------------------------
// Copied from the verified catalog (snake_case, as the registry specification defines them).

export interface DeclaredCommand {
  name: string;
  description: string;
  options?: { name: string; description: string; required?: boolean }[];
}

export interface Listing {
  publisher: string;
  summary: string;
  categories: Category[];
  tags?: string[];
  license: string;
  source: { repo: string };
  links?: { homepage?: string; docs?: string; support?: string };
  icon?: string;
  screenshots?: { path: string; alt: string }[];
  commands?: DeclaredCommand[];
  /** Why it asks for a permission (`SEND_MESSAGES`) or capability (`network`). */
  why?: Record<string, string>;
  previews?: string[];
}

export interface Manifest {
  app_id: string;
  version: string;
  name: string;
  description?: string;
  /** Permission bits, a decimal string. */
  permissions?: string;
  capabilities?: {
    message_content?: boolean;
    members?: boolean;
    presence?: boolean;
    timers?: boolean;
    attachments?: boolean;
    voice?: boolean;
    dms?: boolean;
    storage_bytes?: number;
    network?: string[];
    local_network?: string[];
  };
  events?: string[];
  limits?: { memory_bytes?: number; cpu_ms?: number };
  update_url?: string;
  config?: Record<string, { description: string; default?: string; secret?: boolean }>;
}

interface Change<T> {
  from: T;
  to: T;
}

/** For display only: what changed since `from`. Empty and unchanged fields are left out. */
export interface PermissionDelta {
  from: string;
  permissions_added?: string;
  permissions_removed?: string;
  capabilities_added?: CapabilityFlag[];
  capabilities_removed?: CapabilityFlag[];
  network_added?: string[];
  network_removed?: string[];
  local_network_added?: string[];
  local_network_removed?: string[];
  events_added?: string[];
  events_removed?: string[];
  storage_bytes?: Change<number>;
  update_url?: Change<string | null>;
  config_added?: { key: string; secret?: boolean }[];
  config_removed?: string[];
  memory_bytes?: Change<number | null>;
  cpu_ms?: Change<number | null>;
}

export interface CatalogRelease {
  version: string;
  channel: Channel;
  date: string;
  url: string;
  sha3: string;
  size: number;
  header_hash: string;
  manifest_sha3: string;
  key: string;
  key_changed?: boolean;
  world: string;
  /** Milliseconds since the epoch. */
  created_at: number;
  manifest: Manifest;
  delta?: PermissionDelta;
  source: { repo: string; repo_id?: number; rev: string };
  provenance?: { repo: string; workflow: string; subject_sha256: string };
  changelog?: string;
  yanked?: string;
}

export interface Advisory {
  id: string;
  published: string;
  updated?: string;
  withdrawn?: string;
  severity: Severity;
  summary: string;
  details?: string;
  affected?: { app_id: string; introduced?: string; fixed?: string; delisted?: boolean }[];
  revoked_keys?: string[];
  references?: string[];
}

export interface CatalogPublisher {
  handle: string;
  publisher: {
    name: string;
    url?: string;
    description?: string;
    maintainers: { login: string; github_id: number }[];
    namespaces: { name: string; github_id?: number }[];
    keys: { id: string; added: string; status: 'active' | 'retired' | 'revoked'; revoked?: string }[];
  };
  verified_namespaces: { namespace: string; github_id?: number; key?: string }[];
}

/** A preview script (registry spec, "Previews"). Messages and components use the Zaun message
 * wire shapes; schemas/preview.schema.json has the full form. */
export interface Preview {
  spec: 1;
  title: string;
  steps: PreviewStep[];
}

export type PreviewStep =
  | { kind: 'invoke'; command: string; options?: { name: string; value: string }[] }
  | { kind: 'user_message'; content: string }
  | { kind: 'bot_message'; message: PreviewMessage; replace?: boolean }
  | { kind: 'click'; custom_id: string }
  | { kind: 'select'; custom_id: string; values: string[] }
  | { kind: 'modal'; modal: { custom_id: string; title: string; components: PreviewComponent[] } }
  | { kind: 'submit'; values?: { custom_id: string; value: string }[] };

export interface PreviewMessage {
  content?: string;
  embeds?: Record<string, unknown>[];
  components?: PreviewComponent[];
  flags?: number;
}

/** A component object; `type` selects its kind (1 action row, 2 button, …). */
export interface PreviewComponent {
  type: number;
  [field: string]: unknown;
}
