import Foundation

/// Push-text composition for wire payloads: the Mac attaches pre-formatted
/// text (from the shared `NotificationContentFormatter`) so the Go agent
/// relays instead of formatting, and iOS local notifications render the
/// exact same words as the push.
public extension ApprovalRequestPayload {
    func withComposedPushText() -> ApprovalRequestPayload {
        let isProtected = flaggedCommand != command
        let headline = isProtected ? flaggedCommand : command
        return ApprovalRequestPayload(
            requestID: requestID,
            command: command,
            flaggedCommand: flaggedCommand,
            timestamp: timestamp,
            tabTitle: tabTitle,
            toolName: toolName,
            projectName: projectName,
            branchName: branchName,
            currentDirectory: currentDirectory,
            recentCommand: recentCommand,
            contextNote: contextNote,
            sessionID: sessionID,
            pushTitle: NotificationContentFormatter.approvalTitle(
                toolName: toolName,
                isProtectedAction: isProtected
            ),
            pushSubtitle: NotificationContentFormatter.locationSummary(
                tabTitle: tabTitle,
                projectName: projectName,
                branchName: branchName,
                currentDirectory: currentDirectory
            ),
            pushBody: headline,
            spineSeq: spineSeq,
            severity: severity,
            responseConfirmation: responseConfirmation
        )
    }

    /// Copy with the Mac's event-spine high-water seq attached (the agent
    /// stamps `state_version` from it). Applied at the final send site so
    /// every emission carries the freshest seq.
    func withSpineSeq(_ seq: UInt64?) -> ApprovalRequestPayload {
        ApprovalRequestPayload(
            requestID: requestID,
            command: command,
            flaggedCommand: flaggedCommand,
            timestamp: timestamp,
            tabTitle: tabTitle,
            toolName: toolName,
            projectName: projectName,
            branchName: branchName,
            currentDirectory: currentDirectory,
            recentCommand: recentCommand,
            contextNote: contextNote,
            sessionID: sessionID,
            pushTitle: pushTitle,
            pushSubtitle: pushSubtitle,
            pushBody: pushBody,
            spineSeq: seq,
            severity: severity,
            responseConfirmation: responseConfirmation
        )
    }

    /// Copy with the authoritative risk tier attached. Applied at the approval
    /// send sites so `ApprovalSeverity.classify(...)` runs once on the Mac and
    /// every surface renders the tier the Mac decided.
    func withSeverity(_ severity: ApprovalSeverity) -> ApprovalRequestPayload {
        ApprovalRequestPayload(
            requestID: requestID,
            command: command,
            flaggedCommand: flaggedCommand,
            timestamp: timestamp,
            tabTitle: tabTitle,
            toolName: toolName,
            projectName: projectName,
            branchName: branchName,
            currentDirectory: currentDirectory,
            recentCommand: recentCommand,
            contextNote: contextNote,
            sessionID: sessionID,
            pushTitle: pushTitle,
            pushSubtitle: pushSubtitle,
            pushBody: pushBody,
            spineSeq: spineSeq,
            severity: severity.rawValue,
            responseConfirmation: responseConfirmation
        )
    }
}

public extension RemoteInteractivePrompt {
    func withComposedPushText() -> RemoteInteractivePrompt {
        RemoteInteractivePrompt(
            id: id,
            tabID: tabID,
            tabTitle: tabTitle,
            toolName: toolName,
            projectName: projectName,
            branchName: branchName,
            currentDirectory: currentDirectory,
            prompt: prompt,
            detail: detail,
            options: options,
            detectedAt: detectedAt,
            pushTitle: NotificationContentFormatter.interactivePromptTitle(toolName: toolName),
            pushSubtitle: NotificationContentFormatter.locationSummary(
                tabTitle: tabTitle,
                projectName: projectName,
                branchName: branchName,
                currentDirectory: currentDirectory
            ),
            // Must be carried through: every prompt is composed via this
            // method on its way to the wire, so dropping the flag here made
            // multi-select AskUserQuestion cards indistinguishable from
            // single-choice ones on the phone — the checkbox UI never armed.
            isMultiSelect: isMultiSelect,
            paneID: paneID
        )
    }
}
