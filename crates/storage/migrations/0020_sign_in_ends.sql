-- SPDX-License-Identifier: GPL-3.0-or-later
-- When the sign-in of an account runs out, for a tracker that cannot renew it. NULL: not known,
-- or it is renewed by itself.
ALTER TABLE tracker_accounts ADD COLUMN signed_in_until INTEGER;
