// An invented window, with a title bar and a canvas at a nonzero offset.
// Only these bytes reach the image checks in --controls mode.
import Foundation

func controls(_ directory: URL) throws {
    let turn = Turn(left: 80, top: 30, width: 240, height: 180, innerWidth: 400, innerHeight: 240,
                    startMs: 1000, endMs: 3000)
    let window = CGSize(width: 400, height: 270)
    var results = [String: [Sample]]()
    for mode in ["rotate", "pan", "still", "reverse", "blank"] {
        let path = directory.appendingPathComponent(mode)
        try FileManager.default.createDirectory(at: path, withIntermediateDirectories: false)
        // Frames on either side of the interval must not enter the verdict.
        let frames = try (-1...17).map { try standIn(mode, $0) }
        results[mode] = try samples(frames, turn, window: window, directory: path)
    }
    try emit(results)
}

private func standIn(_ mode: String, _ index: Int) throws -> Frame {
    let width = 800, height = 540
    var pixels = [UInt32](repeating: 0xff087a76, count: width * height)
    func paint(_ x: Int, _ y: Int, _ colour: UInt32) {
        pixels[(120 + y) * width + 160 + x] = colour
    }
    let dark = mode != "reverse"
    for y in 0..<360 {
        for x in 0..<480 {
            let grid = x % 31 == 0
            paint(x, y, dark ? (grid ? 0xff2d3135 : 0xff191c1f) : (grid ? 0xffced1d5 : 0xffebedef))
        }
    }
    if mode != "blank" {
        let direction = mode == "rotate" ? -1 : mode == "reverse" ? 1 : 0
        let theta = Double(45 + direction * index * 9) * .pi / 180
        let pan = mode == "pan" ? (index - 8) * 8 : 0
        // Faint single-pixel marks on a long header with short lateral branches.
        for i in -60...60 {
            for j in 0...(i % 10 == 0 ? 6 : 0) {
                let dx = Double(i * 2) * cos(theta) - Double(j) * sin(theta)
                let dy = 0.58 * (Double(i * 2) * sin(theta) + Double(j) * cos(theta))
                paint(240 + pan + Int(dx), 180 + Int(dy), dark ? 0xff142c2e : 0xffd3e5e6)
            }
        }
    }
    // A moving patch of the result colour, over the middle of the drawing.
    for y in 176...184 {
        for x in 220...228 { paint(x + index * 2, y, 0xff05908b) }
    }
    let bytes = try pixels.withUnsafeBytes { try NSData(bytes: $0.baseAddress, length: $0.count).compressed(using: .lz4) }
    return Frame(displayMs: Double(1000 + index * 125), width: width, height: height, stride: width * 4, bytes: bytes)
}
