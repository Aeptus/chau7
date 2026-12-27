"""Exact, per-pane exceptions for the production updater test suite."""

import uuid


class AcknowledgementTests:
    def test_repeated_acknowledgements_are_exact_and_fail_closed(self):
        tabs = [str(uuid.uuid4()) for _ in range(3)]
        panes = {i: {"ai_provider": "codex"} for i in range(1, 4)}
        state = {"identity": {"panes": panes, "tabs": {tab: {"panes": {i: panes[i]}} for i, tab in enumerate(tabs, 1)}}}
        args = ["--dry-run", "--app", "a", "--receipt", "r", "--expected-sha", self.revision]
        for i, tab in enumerate(tabs, 1):
            args.extend(["--allow-missing-codex-pane", f"{tab}:{i}"])
        selected = self.updater.make_parser().parse_args(args).allow_missing_codex_pane

        def audit(pairs):
            return self.updater.require_codex_resume_histories(state, self.root, allowed_missing_panes=pairs)

        self.assertEqual([entry["status"] for entry in audit(selected)], ["acknowledged_missing_identity"] * 3)
        for invalid in [selected[:-1], selected + selected[:1], [(tabs[1], 1)] + selected[1:]]:
            with self.assertRaises(self.updater.UpdateError):
                audit(invalid)
        panes[2]["ai_session_id"] = str(uuid.uuid4())
        with self.assertRaises(self.updater.UpdateError):
            audit(selected)

    def test_native_resume_audit_acknowledges_only_the_specified_missing_pane(self):
        tab_uuid = str(uuid.uuid4())
        pane = {"ai_provider": "codex"}
        identity = {"tabs": {tab_uuid: {"panes": {1: pane}}}, "panes": {1: pane}}
        state = {"identity": identity}
        selector = self.updater.parse_saved_pane(f"{tab_uuid}:1")
        entries = self.updater.require_codex_resume_histories(state, self.root, allowed_missing_panes=[selector])
        self.assertEqual(entries[0]["status"], "acknowledged_missing_identity")

        identity["panes"][2] = {"ai_provider": "codex"}
        with self.assertRaisesRegex(self.updater.UpdateError, "1 active saved Codex"):
            self.updater.require_codex_resume_histories(state, self.root, allowed_missing_panes=[selector])
        with self.assertRaisesRegex(self.updater.UpdateError, "absent from the specified saved tab"):
            self.updater.require_codex_resume_histories(state, self.root, allowed_missing_panes=[(tab_uuid, 2)])
        with self.assertRaisesRegex(self.updater.UpdateError, "absent from the specified saved tab"):
            self.updater.require_codex_resume_histories(
                state, self.root, allowed_missing_panes=[(str(uuid.uuid4()), 1)]
            )

        pane["ai_session_id"] = str(uuid.uuid4())
        with self.assertRaisesRegex(self.updater.UpdateError, "no longer has a missing native identity"):
            self.updater.require_codex_resume_histories(state, self.root, allowed_missing_panes=[selector])
