import SwiftUI
import UIKit

struct ContentView: View {
    var body: some View {
        ComposeRootHost()
            .ignoresSafeArea(.keyboard)
    }
}

private struct ComposeRootHost: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> UIViewController {
        makeRootViewController()
    }

    func updateUIViewController(_ uiViewController: UIViewController, context: Context) {}
}
