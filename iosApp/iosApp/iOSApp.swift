import SwiftUI
import UIKit
import GripZeroApp

@main
struct iOSApp: App {
    var body: some Scene {
        WindowGroup {
            ContentView()
        }
    }
}

// Forward into the Kotlin ComposeUIViewController factory exported by the shared framework.
func makeRootViewController() -> UIViewController {
    MainViewControllerKt.MainViewController()
}
