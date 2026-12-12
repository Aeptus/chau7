import Foundation

/// API adapter for the existing issue worker. Validate the worker's UTF-16
/// limit before starting a request. Never truncate a user's report.
enum RemoteIssueService {
    static let maxBodyLength = 65_535
    private static let endpoint = URL(string: "https://issues.chau7.sh")
    private static let timeout: TimeInterval = 15

    private struct Receipt: Decodable {
        let ok: Bool
        let issueNumber: Int

        enum CodingKeys: String, CodingKey {
            case ok
            case issueNumber = "issue_number"
        }
    }

    static func validateSize(_ report: String) throws {
        guard report.trimmingCharacters(in: .whitespacesAndNewlines).utf16.count <= maxBodyLength else {
            throw IssueReportSubmissionError.tooLong
        }
    }

    static func post(
        _ report: String,
        appVersion: String,
        deviceID: String,
        token: String
    ) async throws -> Int? {
        guard let url = endpoint, url.scheme == "https", url.host != nil else {
            throw IssueReportSubmissionError.invalidEndpoint
        }
        try validateSize(report)
        let payload = [
            "title": "iOS issue report from Chau7 Remote \(appVersion)",
            "body": report,
        ]
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        request.setValue(deviceID, forHTTPHeaderField: "X-Chau7-Device-ID")
        request.setValue("ios", forHTTPHeaderField: "X-Chau7-Role")
        request.httpBody = try JSONEncoder().encode(payload)
        request.timeoutInterval = timeout

        let (data, response) = try await URLSession.shared.data(for: request)
        return try receipt(data: data, response: response)
    }

    static func receipt(data: Data, response: URLResponse) throws -> Int? {
        guard let httpResponse = response as? HTTPURLResponse else {
            throw IssueReportSubmissionError.invalidResponse
        }
        guard httpResponse.statusCode == 200 || httpResponse.statusCode == 201 else {
            if httpResponse.statusCode == 429 {
                throw IssueReportSubmissionError.rateLimited
            }
            throw IssueReportSubmissionError.server(status: httpResponse.statusCode)
        }
        guard let receipt = try? JSONDecoder().decode(Receipt.self, from: data),
              receipt.ok, receipt.issueNumber >= 0 else {
            throw IssueReportSubmissionError.invalidResponse
        }
        // The worker returns zero when GitHub did not supply an issue number.
        return receipt.issueNumber == 0 ? nil : receipt.issueNumber
    }
}

enum IssueReportSubmissionError: LocalizedError, Equatable {
    case invalidEndpoint
    case invalidResponse
    case tooLong
    case rateLimited
    case authenticationUnavailable
    case server(status: Int)

    var errorDescription: String? {
        switch self {
        case .invalidEndpoint:
            return "Issue reporting is not configured correctly."
        case .invalidResponse:
            return "Could not confirm issue creation. Check for an existing issue before retrying."
        case .tooLong:
            return "The report is too long. Shorten it, turn off diagnostics, or share it as a file."
        case .rateLimited:
            return "Too many reports were submitted recently. Please try again later."
        case .authenticationUnavailable:
            return "Issue reporting requires a valid Mac pairing. Export the report and try again after reconnecting."
        case let .server(status):
            return "The issue service returned HTTP \(status)."
        }
    }
}

/// Only a matching in-flight request may settle this draft.
enum IssueSubmission: Equatable {
    case editing
    case sending(UUID)
    case submitted(Int?)
    case failed(String)

    var activeID: UUID? {
        guard case let .sending(id) = self else { return nil }
        return id
    }

    var canStart: Bool {
        switch self {
        case .editing, .failed: return true
        case .sending, .submitted: return false
        }
    }

    mutating func begin() {
        guard canStart else { return }
        self = .sending(UUID())
    }

    mutating func finish(_ id: UUID, result: Result<Int?, Error>) {
        guard activeID == id else { return }
        switch result {
        case let .success(number): self = .submitted(number)
        case let .failure(error): self = .failed(error.localizedDescription)
        }
    }

    mutating func cancel() {
        if activeID != nil { self = .editing }
    }
}
