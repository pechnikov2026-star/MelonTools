import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// Shared recycle bin for removed Codex and Antigravity accounts.
///
/// One sheet serves both pools: the row says which platform it came from, so
/// the user does not have to remember where an account was removed.
struct AccountTrashSheet: View {
    @ObservedObject private var trash = AccountTrashStore.shared
    @Environment(\.dismiss) private var dismiss

    @State private var confirmEmpty = false
    @State private var exportTarget: TrashedAccount?
    @State private var restoreError: String?

    private static let dayFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateStyle = .medium
        formatter.timeStyle = .none
        return formatter
    }()

    var body: some View {
        VStack(alignment: .leading, spacing: MTTheme.s4) {
            HStack(spacing: MTTheme.s3) {
                Image(systemName: "trash")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundStyle(MTTheme.gold)
                Text(L("Trash"))
                    .font(MTTheme.display(20))
                    .foregroundStyle(MTTheme.textPrimary)
                Spacer()
                if !trash.entries.isEmpty {
                    MTGlassButton(title: L("Empty trash"), systemImage: "trash.slash", size: .small, tint: MTTheme.ruby) {
                        confirmEmpty = true
                    }
                }
            }

            Text(String(
                format: L("Removed accounts stay here for %d days, then their credentials are deleted."),
                AccountTrashStore.retentionDays
            ))
            .font(MTTheme.body(12))
            .foregroundStyle(MTTheme.textSecondary)

            if let message = restoreError ?? trash.lastError {
                HStack(alignment: .top, spacing: MTTheme.s2) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(MTTheme.warn)
                    Text(message)
                        .font(MTTheme.mono(10))
                        .foregroundStyle(MTTheme.textPrimary)
                        .textSelection(.enabled)
                    Spacer(minLength: 0)
                }
                .padding(MTTheme.s2)
                .background(MTTheme.warn.opacity(0.10), in: RoundedRectangle(cornerRadius: MTTheme.rSmall))
            }

            if trash.entries.isEmpty {
                MTEmptyState(
                    systemImage: "trash",
                    title: L("The trash is empty"),
                    subtitle: L("Accounts you remove from a pool appear here and can be restored.")
                )
                .frame(height: 170)
            } else {
                ScrollView {
                    VStack(spacing: MTTheme.s2) {
                        ForEach(trash.entries) { entry in
                            row(entry)
                        }
                    }
                }
                .frame(maxHeight: 380)
            }

            HStack {
                Spacer()
                MTGlassButton(title: L("Close"), tint: MTTheme.textSecondary) { dismiss() }
            }
        }
        .padding(MTTheme.s5)
        .frame(width: 640)
        .background(MTTheme.background)
        .onAppear { trash.load() }
        .confirmationDialog(
            L("Empty the trash?"),
            isPresented: $confirmEmpty,
            titleVisibility: .visible
        ) {
            Button(L("Delete forever"), role: .destructive) { trash.empty() }
            Button(L("Cancel"), role: .cancel) {}
        } message: {
            Text(L("Every account in the trash is deleted for good, including its credentials."))
        }
        .confirmationDialog(
            L("Export account credentials?"),
            isPresented: Binding(
                get: { exportTarget != nil },
                set: { if !$0 { exportTarget = nil } }
            ),
            titleVisibility: .visible
        ) {
            Button(L("Choose file")) {
                if let target = exportTarget { presentSavePanel(for: target) }
                exportTarget = nil
            }
            Button(L("Cancel"), role: .cancel) { exportTarget = nil }
        } message: {
            Text(L("The exported file contains login credentials. Anyone who opens it can sign in as this account."))
        }
    }

    private func row(_ entry: TrashedAccount) -> some View {
        HStack(spacing: MTTheme.s3) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: MTTheme.s2) {
                    MTStatusPill(
                        text: entry.platform.title,
                        status: entry.platform == .codex ? .ok : .idle
                    )
                    Text(entry.displayName)
                        .font(MTTheme.body(12, weight: .semibold))
                        .foregroundStyle(MTTheme.textPrimary)
                        .lineLimit(1)
                }
                Text(expiryText(entry))
                    .font(MTTheme.mono(9))
                    .foregroundStyle(MTTheme.textSecondary)
            }
            Spacer(minLength: 0)
            MTGlassButton(title: L("Restore"), systemImage: "arrow.uturn.backward", size: .small, tint: MTTheme.emerald) {
                restore(entry)
            }
            MTGlassButton(title: L("Export"), systemImage: "square.and.arrow.up", size: .small, tint: MTTheme.cyan) {
                exportTarget = entry
            }
            MTGlassButton(title: L("Delete forever"), systemImage: "trash", size: .small, tint: MTTheme.ruby) {
                trash.deletePermanently(entry)
            }
        }
        .padding(MTTheme.s3)
        .background(MTTheme.surface.opacity(0.5), in: RoundedRectangle(cornerRadius: MTTheme.rSmall))
    }

    private func expiryText(_ entry: TrashedAccount) -> String {
        let deleted = Self.dayFormatter.string(from: entry.deletedAt)
        let days = max(0, Calendar.current.dateComponents([.day], from: Date(), to: entry.expiresAt).day ?? 0)
        return String(format: L("Deleted %@ · gone in %d days"), deleted, days)
    }

    private func restore(_ entry: TrashedAccount) {
        restoreError = nil
        Task {
            let ok = await trash.restore(entry)
            if !ok {
                restoreError = trash.lastError
            }
        }
    }

    private func presentSavePanel(for entry: TrashedAccount) {
        guard let data = trash.exportData(for: entry) else {
            restoreError = L("Could not prepare the export file.")
            return
        }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = Self.fileName(for: entry)
        panel.allowedContentTypes = [.json]
        panel.canCreateDirectories = true
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            try data.write(to: url, options: [.atomic])
        } catch {
            restoreError = L("Could not write the export file.")
        }
    }

    private static func fileName(for entry: TrashedAccount) -> String {
        let raw = "\(entry.platform.rawValue)-\(entry.displayName)"
        let safe = raw.map { character -> Character in
            character.isLetter || character.isNumber || character == "-" || character == "_" || character == "."
                ? character
                : "-"
        }
        return String(safe) + ".json"
    }
}
