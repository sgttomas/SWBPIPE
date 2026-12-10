// Trial only. Lists the on-screen windows the window server reports (owner, layer, bounds, and the title where the
// system permits reading it), so the log shows whether the application's window is really on screen.
import CoreGraphics
import Foundation

let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
guard let list = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] else {
  print("CGWindowListCopyWindowInfo returned nothing")
  exit(1)
}
print("on-screen windows: \(list.count)")
for window in list {
  let owner = window[kCGWindowOwnerName as String] as? String ?? "?"
  let pid = window[kCGWindowOwnerPID as String] as? Int ?? -1
  let layer = window[kCGWindowLayer as String] as? Int ?? -1
  let name = window[kCGWindowName as String] as? String ?? "(title not readable)"
  let bounds = window[kCGWindowBounds as String] as? [String: Any] ?? [:]
  let onScreen = window[kCGWindowIsOnscreen as String] as? Bool ?? false
  print("owner=\(owner) pid=\(pid) layer=\(layer) onscreen=\(onScreen) title=\(name) bounds=\(bounds)")
}
