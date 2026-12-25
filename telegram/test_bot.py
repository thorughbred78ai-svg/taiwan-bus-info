#!/usr/bin/env python3
"""Offline unit tests for the Telegram example (mock API, no token/network).

Run:  python3 -m unittest telegram.test_bot -v
  or: python3 telegram/test_bot.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from bot import (  # noqa: E402
    BusTelegramBot,
    MockBusApi,
    SubscriptionStore,
    parse_allowed_chat_ids,
)

ALLOWED = 111
STRANGER = 999


def make_bot() -> BusTelegramBot:
    return BusTelegramBot(MockBusApi(), allowed_chat_ids={ALLOWED},
                          store=SubscriptionStore())


class WhitelistTest(unittest.TestCase):
    def test_stranger_only_gets_chatid_hint(self):
        bot = make_bot()
        reply = bot.handle_message(STRANGER, "/eta 307 台北車站")
        self.assertIn("未授權", reply)
        self.assertNotIn("到站預估", reply.replace("未授權", ""))

    def test_stranger_can_learn_own_chat_id(self):
        bot = make_bot()
        self.assertIn(str(STRANGER), bot.handle_message(STRANGER, "/chatid"))
        self.assertIn("TELEGRAM_ALLOWED_CHAT_IDS",
                      bot.handle_message(STRANGER, "/start"))

    def test_parse_allowed_chat_ids(self):
        self.assertEqual(parse_allowed_chat_ids("1, 2 -1003"), {1, 2, -1003})
        self.assertEqual(parse_allowed_chat_ids(""), set())
        with self.assertRaises(SystemExit):
            parse_allowed_chat_ids("not-a-number")


class CommandTest(unittest.TestCase):
    def setUp(self):
        self.bot = make_bot()

    def test_help_lists_commands(self):
        reply = self.bot.handle_message(ALLOWED, "/help")
        for cmd in ("/routes", "/eta", "/nearby", "/plan", "/subscribe"):
            self.assertIn(cmd, reply)

    def test_health_summary_routes(self):
        self.assertIn("taiwan-bus-info", self.bot.handle_message(ALLOWED, "/health"))
        self.assertIn("即時車輛 2", self.bot.handle_message(ALLOWED, "/summary"))
        reply = self.bot.handle_message(ALLOWED, "/routes 307")
        self.assertIn("板橋 → 撫遠街", reply)

    def test_route_and_eta(self):
        reply = self.bot.handle_message(ALLOWED, "/route 307")
        self.assertIn("即時車輛：2 輛", reply)
        reply = self.bot.handle_message(ALLOWED, "/eta 307 台北車站")
        self.assertIn("約 4 分", reply)          # outbound ETA 240s
        self.assertIn("尚未發車", reply)          # return direction label
        # 台/臺 are treated as equivalent in stop matching.
        self.assertIn("約 4 分", self.bot.handle_message(ALLOWED, "/eta 307 臺北車站"))

    def test_city_token_is_extracted(self):
        reply = self.bot.handle_message(
            ALLOWED, "/eta city=NewTaipeiOpen 307 台北車站")
        self.assertIn("約 4 分", reply)

    def test_nearby_plan_directory(self):
        self.assertIn("台北101", self.bot.handle_message(
            ALLOWED, "/nearby 25.0338 121.5645 800"))
        reply = self.bot.handle_message(ALLOWED, "/plan 台北101 > 板橋車站 18:30")
        self.assertIn("19:15", reply)
        self.assertIn("估算", reply)
        self.assertIn("桃園市", self.bot.handle_message(ALLOWED, "/directory 桃園"))

    def test_bad_usage_is_reported_not_raised(self):
        self.assertIn("參數錯誤", self.bot.handle_message(ALLOWED, "/nearby abc"))
        self.assertIn("未知指令", self.bot.handle_message(ALLOWED, "/nope"))
        self.assertIsNone(self.bot.handle_message(ALLOWED, "hello"))


class SubscriptionTest(unittest.TestCase):
    def test_subscribe_push_once_then_unsubscribe(self):
        bot = make_bot()
        reply = bot.handle_message(ALLOWED, "/subscribe 307 台北車站 5")
        self.assertIn("已訂閱 #1", reply)
        self.assertIn("#1", bot.handle_message(ALLOWED, "/subscriptions"))

        due = bot.check_subscriptions()  # mock ETA 240s <= 5 min threshold
        self.assertEqual(len(due), 1)
        self.assertEqual(due[0][0], ALLOWED)
        self.assertIn("307", due[0][1])
        self.assertEqual(bot.check_subscriptions(), [])  # dedup until re-arm

        self.assertIn("已取消訂閱 #1",
                      bot.handle_message(ALLOWED, "/unsubscribe 1"))
        self.assertIn("沒有訂閱", bot.handle_message(ALLOWED, "/subscriptions"))

    def test_subscribe_unknown_stop_is_rejected(self):
        bot = make_bot()
        reply = bot.handle_message(ALLOWED, "/subscribe 307 不存在的站 5")
        self.assertIn("未建立訂閱", reply)
        self.assertEqual(bot.store.items, [])

    def test_push_never_goes_to_revoked_chat(self):
        bot = make_bot()
        bot.handle_message(ALLOWED, "/subscribe 307 台北車站 5")
        bot.allowed.clear()
        self.assertEqual(bot.check_subscriptions(), [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
