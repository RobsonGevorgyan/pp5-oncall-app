ALTER TABLE rotations DROP CONSTRAINT IF EXISTS rotations_member_id_fkey;
ALTER TABLE rotations ALTER COLUMN member_id DROP NOT NULL;
ALTER TABLE rotations
  ADD CONSTRAINT rotations_member_id_fkey
  FOREIGN KEY (member_id)
  REFERENCES members(id)
  ON DELETE SET NULL;
