// An invented window, with a title bar and a canvas at a nonzero offset.
// Only these bytes reach the image checks in --controls mode.
import Foundation

private struct Motion: Decodable {
    let region: Turn
    let moves: [Double]
}

func controls(_ directory: URL) throws {
    let motion = try JSONDecoder().decode(Motion.self, from: Data(contentsOf: directory.appendingPathComponent("motion.json")))
    let turn = motion.region
    guard motion.moves.count == 17, let initial = motion.moves.first, let last = motion.moves.last, last > initial
    else { throw Failure("No turn input from driver") }
    let window = CGSize(width: 400, height: 270)
    var results = [String: [Sample]]()
    for mode in ["rotate", "pan", "still", "reverse", "blank"] {
        let path = directory.appendingPathComponent(mode)
        try FileManager.default.createDirectory(at: path, withIntermediateDirectories: false)
        // Frames on either side of the interval must not enter the verdict.
        let frames = try (-1...17).map { index in
            let fraction = (motion.moves[min(16, max(0,index))] - initial) / (last - initial)
            let at = turn.startMs + Double(index) * (turn.endMs - turn.startMs) / 16
            return try standIn(mode, index, fraction, at)
        }
        results[mode] = try samples(frames, turn, window: window, directory: path)
    }
    try emit(results)
}

private func standIn(_ mode: String, _ index: Int, _ fraction: Double, _ at: Double) throws -> Frame {
    let width = 800, height = 540
    var pixels = [UInt32](repeating: 0xff087a76, count: width * height)
    func paint(_ x: Int, _ y: Int, _ colour: UInt32) {
        pixels[(120 + y) * width + 160 + x] = colour
    }
    let dark = mode != "reverse"
    for y in 0..<360 {
        for x in 0..<480 {
            let grid = x % 31 == 0 || y % 27 == 0
            paint(x, y, dark ? (grid ? 0xff2d3135 : 0xff191c1f) : (grid ? 0xffced1d5 : 0xffebedef))
        }
    }
    if mode != "blank" {
        let direction = mode == "rotate" ? -1 : mode == "reverse" ? 1 : 0
        let theta = (45 + Double(direction) * fraction * 144) * .pi / 180
        let pan = mode == "pan" ? Int((fraction - 0.5) * 128) : 0
        // Faint single-pixel marks on a long header with short lateral branches.
        for i in -60...60 {
            for j in 0...(i % 10 == 0 ? 6 : 0) {
                let dx = Double(i * 2) * cos(theta) - Double(j) * sin(theta)
                let dy = 0.58 * (Double(i * 2) * sin(theta) + Double(j) * cos(theta))
                paint(240 + pan + Int(dx), 180 + Int(dy), dark ? 0xff142c2e : 0xffd3e5e6)
            }
        }
    }
    // Neutral label plates with dark glyphs partially obscure the rack.
    for row in 0..<8 {
        for col in 0..<10 {
            let left = 8 + col * 46 + (index + row) % 9
            for y in 0..<8 {
                for x in 0..<25 {
                    paint(left + x, 8 + row * 42 + y, (x % 4 == 1 && y > 1 && y < 7) ? 0xff333333 : 0xffeeeeee)
                }
            }
        }
    }
    // A moving patch of the result colour, over the middle of the drawing.
    for y in 176...184 {
        for x in 220...228 { paint(x + index * 2, y, 0xff05908b) }
    }
    let bytes = try pixels.withUnsafeBytes { try NSData(bytes: $0.baseAddress, length: $0.count).compressed(using: .lz4) }
    return Frame(displayMs: at, width: width, height: height, stride: width * 4, bytes: bytes)
}
