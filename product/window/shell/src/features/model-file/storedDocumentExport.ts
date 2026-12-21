export type Identity = Readonly<{
  name: string;
  state: string;
  bytes: number;
  schema_version: string;
  sha256: string;
}>;

export type Receipt = Readonly<{
  file: Identity;
  revision: number;
  replaced?: boolean;
  durability?: string;
}>;

export function confirmed(receipt: Receipt) {
  const file = receipt?.file;
  if (typeof file?.name !== "string" || !file.name.trim() ||
      typeof file.schema_version !== "string" || !file.schema_version.trim() ||
      !Number.isSafeInteger(file.bytes) || file.bytes < 1 ||
      ![file.sha256,file.state].every(value => typeof value === "string" && /^[0-9a-f]{64}$/.test(value))) {
    throw Error("Incomplete file identity");
  }
  return file;
}
