/** A run's couplings, each on or off, side by side (fabelica#39): fabelica's OPC UA `server` (`port`,
 *  `host`, the address its endpoints name, none: the default route's network's; its clients' login
 *  `serverUser`, `serverPassword`, none: anonymous; `serverSecure`), its OPC UA `client` of a PLC (`url`,
 *  `template`, `nodes`: the node ids of signals the template does not give; its login `user`,
 *  `password`; `secure`: signed and encrypted), `profinet` (`pn`, the pn-device-sim's address;
 *  `channels`). Each input one source: a PROFINET channel takes it from the client's template.
 *  `mode`: a project's one coupling from before, read once ([migrated]). */
export interface Coupling { server: boolean; client: boolean; profinet: boolean; port: number; url: string; template: string; nodes?: Record<string, string>; user?: string; password?: string; secure?: boolean; host?: string; serverUser?: string; serverPassword?: string; serverSecure?: boolean; pn?: string; channels?: Record<string, string>; mqtt?: boolean; broker?: string; mqttUser?: string; mqttPassword?: string; clientId?: string; statusTopic?: string; mode?: "off" | "server" | "client" | "profinet" }
const COUPLING: Coupling = { server: false, client: false, profinet: false, port: 4840, url: "opc.tcp://192.168.0.1:4840", template: 'ns=3;s="DB_Sim"."{name}"', pn: "http://127.0.0.1:8099", broker: "mqtt://127.0.0.1:1883" };
/** A coupling as written, of today or from before (one `mode`: its switch on, a server's login its own). */
export function migrated(c: Partial<Coupling>): Coupling {
  const { mode, ...now } = { ...COUPLING, ...c };
  if (!mode || c.server !== undefined || c.client !== undefined || c.profinet !== undefined) return now;
  return { ...now, server: mode === "server", client: mode === "client", profinet: mode === "profinet", ...(mode === "server" && { serverUser: now.user, serverPassword: now.password, serverSecure: now.secure, user: undefined, password: undefined, secure: undefined }) };
}
/** Where a run's couplings take signal `g`, each that does: the server's node, the client's (its own or
 *  the template's, where no PROFINET channel takes the signal), its channel. */
export function couplingTargets(c: Coupling, g: { name: string; node?: string }): string[] {
  const channel = c.profinet ? c.channels?.[g.name]?.trim() || undefined : undefined, own = c.nodes?.[g.name]?.trim();
  return [...(c.server ? [`ns=2;s=${g.node ?? g.name}`] : []), ...(c.client && (own || !channel) ? [own || c.template.replace("{name}", g.name)] : []), ...(channel ? [channel] : [])];
}
// A project is a folder: its `fabelica.json` holds the coupling and the snapshots of the diagrams
// there. A diagram in no folder yet: the coupling last used on this machine (localStorage).
// A login's password is this session's only (by server and user): never in a file, nor in the
// browser's storage. (One in a project's file from before is used, and not written again.)
const passwords = new Map<string, string>();
const clientKey = (c: Coupling) => `${c.url}|${c.user ?? ""}`, serverKey = (c: Coupling) => `server ${c.port}|${c.serverUser ?? ""}`, mqttKey = (c: Coupling) => `${c.broker ?? ""}|${c.mqttUser ?? ""}`;
export const withPassword = (c: Coupling): Coupling => ({ ...c, password: passwords.get(clientKey(c)) ?? c.password, serverPassword: passwords.get(serverKey(c)) ?? c.serverPassword, mqttPassword: passwords.get(mqttKey(c)) ?? c.mqttPassword });
export const noPassword = ({ password: _, serverPassword: __, mqttPassword: ___, ...c }: Coupling) => c;
export function savedCoupling(): Coupling {
  try {
    return withPassword(migrated(JSON.parse(localStorage.getItem("fabelica.coupling") ?? "{}")));
  } catch {
    return COUPLING;
  }
}
/** A coupling set: its passwords this session's (by server and user), the rest the one last used on
 *  this machine. */
export function keepCoupling(c: Coupling) {
  if (c.password) passwords.set(clientKey(c), c.password);
  if (c.serverPassword) passwords.set(serverKey(c), c.serverPassword);
  if (c.mqttPassword) passwords.set(mqttKey(c), c.mqttPassword);
  localStorage.setItem("fabelica.coupling", JSON.stringify(noPassword(c)));
}
