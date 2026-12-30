// What the service sends and receives: see crates/ipc/src/types.rs.

export type Choice = string | { asetek: string } | { game: string } | { custom: boolean };
export type Template = { asetek: string } | { custom: string };
export type Setting = [name: string, value: number];
export type Limit = [name: string, min: number, max: number];

export type Request =
  | { request: "state" | "refresh" }
  | { request: "activate"; name: string; slot: number | null }
  | { request: "assign"; game: string; choice: Choice | null }
  | { request: "customize"; game: string; from: Template | null; settings: Record<string, number> }
  | { request: "set"; option: Option };

export type Option =
  | { name: "automatic" | "recommended" | "autostart"; value: boolean }
  | { name: "theme"; value: Theme | null }
  | { name: "default_profile" | "language" | "model"; value: string | null };

export type Theme = "light" | "dark";

export interface Failure {
  code:
    | "no_daemon"
    | "no_base"
    | "no_reply"
    | "not_ready"
    | "no_profile"
    | "ambiguous"
    | "unknown_game"
    | "preset_unavailable"
    | "preset_missing"
    | "custom_missing"
    | "no_custom"
    | "no_template"
    | "circular"
    | "bad_value"
    | "no_model"
    | "profiles_changed"
    | "other";
  name?: string;
  detail?: string;
}

export interface Switched {
  code: "switched";
  profile: string;
  changed: boolean;
  source: "chosen" | "recommended" | "modified" | "custom_outdated";
}

export interface Config {
  default_profile?: string;
  automatic: boolean;
  recommended: boolean;
  language?: string;
  theme?: Theme;
  model?: string;
  games: Record<string, Choice>;
}

export type DeviceKind = "wheelbase" | "wheel" | "pedals" | "handbrake" | "shifter";

export interface Base {
  model: string;
  max_torque_nm: number | null;
  active: number;
  operational: boolean;
  forces_enabled: boolean;
  high_torque: boolean;
  motor_faults: number;
}

export interface Profile {
  index: number;
  name: string;
  settings: Setting[];
}

export interface Preset {
  name: string;
  state: "unavailable" | "missing" | "ready" | "modified";
  slot: string | null;
  detail: string | null;
  file: string | null;
  settings: Setting[];
}

export interface Game {
  id: string;
  name: string;
  presets: Preset[];
  custom: Preset | null;
}

export interface View {
  version: string;
  config: Config;
  presets: "unknown" | "updating" | "up_to_date" | "offline";
  autostart: boolean;
  devices: { kind: DeviceKind; name: string }[];
  message: Switched | Failure | null;
  error: Failure | null;
  installed: string[];
  running: string | null;
  base: Base | null;
  model: string | null;
  limits: Limit[];
  profiles: Profile[];
  games: Game[];
}

// What the interface reads from the devices: see crates/ui/src/inputs.rs.

export interface Controller {
  kind: DeviceKind;
  name: string;
  received: boolean;
  axes: [name: string, value: number][];
  buttons: boolean[];
  hats: (number | null)[];
}

export interface Inputs {
  controllers: Controller[];
  failed: { kind: DeviceKind; name: string; detail: string }[];
  error: string | null;
}
