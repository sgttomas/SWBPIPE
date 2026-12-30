export type Identity = Readonly<{
  name: string;
  state: string;
  bytes: number;
  schema_version: string;
  sha256: string;
}>;

/** Opening a project reads only part of its file, so only a save can state the hash of all its bytes. */
export type ProjectIdentity = Omit<Identity, "sha256"> & Readonly<{sha256?: string}>;

export type ProjectReceipt = Readonly<{
  file: Omit<Identity, "sha256"> & Readonly<{sha256: string | null}>;
  revision: number;
  replaced?: boolean;
  durability?: string;
  missing?: readonly string[];
  solves?: number;
}>;

export type Receipt = Readonly<{
  file: Identity;
  revision: number;
  replaced?: boolean;
  durability?: string;
}>;

const digest = (value: unknown) => typeof value === "string" && /^[0-9a-f]{64}$/.test(value);

function described(file: ProjectReceipt["file"]) {
  return typeof file?.name === "string" && !!file.name.trim() &&
    typeof file.schema_version === "string" && !!file.schema_version.trim() &&
    Number.isSafeInteger(file.bytes) && file.bytes >= 1 && digest(file.state);
}

export function confirmed(receipt: Receipt) {
  const file = receipt?.file;
  if (!described(file) || !digest(file.sha256)) throw Error("Incomplete file identity");
  return file;
}

export function confirmedProject(receipt: ProjectReceipt, opening: boolean): ProjectIdentity {
  const file = receipt?.file;
  if (!described(file) || !(digest(file.sha256) || (opening && file.sha256 === null))) {
    throw Error("Incomplete file identity");
  }
  const {sha256, ...rest} = file;
  return sha256 === null ? rest : {...rest, sha256};
}
