// A small ZIP writer, storage method only. A PNG is already compressed, so
// deflating it again would only cost time. One archive keeps a PNG sequence to
// a single download.

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

export function crc32(data: Uint8Array): number {
  let c = 0xffffffff;
  for (let i = 0; i < data.length; i += 1) c = CRC_TABLE[(c ^ data[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

interface Entry {
  name: Uint8Array;
  crc: number;
  size: number;
  offset: number;
}

export class ZipWriter {
  private parts: BlobPart[] = [];
  private entries: Entry[] = [];
  private offset = 0;
  private readonly stamp: { time: number; date: number };

  constructor() {
    const d = new Date();
    const time = ((d.getHours() & 31) << 11) | ((d.getMinutes() & 63) << 5) | ((d.getSeconds() / 2) & 31);
    const date = (((d.getFullYear() - 1980) & 127) << 9) | (((d.getMonth() + 1) & 15) << 5) | (d.getDate() & 31);
    this.stamp = { time, date };
  }

  add(name: string, bytes: Uint8Array<ArrayBuffer>): void {
    const nameBytes = new TextEncoder().encode(name);
    const crc = crc32(bytes);
    const header = new Uint8Array(30 + nameBytes.length);
    const v = new DataView(header.buffer);
    v.setUint32(0, 0x04034b50, true); // local file header
    v.setUint16(4, 20, true); // version needed
    v.setUint16(6, 0x0800, true); // UTF-8 file name
    v.setUint16(8, 0, true); // stored, not deflated
    v.setUint16(10, this.stamp.time, true);
    v.setUint16(12, this.stamp.date, true);
    v.setUint32(14, crc, true);
    v.setUint32(18, bytes.length, true);
    v.setUint32(22, bytes.length, true);
    v.setUint16(26, nameBytes.length, true);
    v.setUint16(28, 0, true);
    header.set(nameBytes, 30);

    this.entries.push({ name: nameBytes, crc, size: bytes.length, offset: this.offset });
    this.parts.push(header, bytes);
    this.offset += header.length + bytes.length;
  }

  get count(): number {
    return this.entries.length;
  }

  finish(): Blob {
    const central: Uint8Array<ArrayBuffer>[] = [];
    let centralSize = 0;

    for (const entry of this.entries) {
      const header = new Uint8Array(46 + entry.name.length);
      const v = new DataView(header.buffer);
      v.setUint32(0, 0x02014b50, true); // central directory header
      v.setUint16(4, 20, true); // version made by
      v.setUint16(6, 20, true); // version needed
      v.setUint16(8, 0x0800, true); // UTF-8
      v.setUint16(10, 0, true); // stored
      v.setUint16(12, this.stamp.time, true);
      v.setUint16(14, this.stamp.date, true);
      v.setUint32(16, entry.crc, true);
      v.setUint32(20, entry.size, true);
      v.setUint32(24, entry.size, true);
      v.setUint16(28, entry.name.length, true);
      v.setUint16(30, 0, true); // extra
      v.setUint16(32, 0, true); // comment
      v.setUint16(34, 0, true); // disk
      v.setUint16(36, 0, true); // internal attributes
      v.setUint32(38, 0, true); // external attributes
      v.setUint32(42, entry.offset, true);
      header.set(entry.name, 46);
      central.push(header);
      centralSize += header.length;
    }

    const end = new Uint8Array(22);
    const v = new DataView(end.buffer);
    v.setUint32(0, 0x06054b50, true); // end of central directory
    v.setUint16(8, this.entries.length, true);
    v.setUint16(10, this.entries.length, true);
    v.setUint32(12, centralSize, true);
    v.setUint32(16, this.offset, true);

    return new Blob([...this.parts, ...central, end], { type: 'application/zip' });
  }
}
