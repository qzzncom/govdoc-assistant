-- 清理旧版本中曾允许勾选的写作必需字段。
-- 不改变表结构，仅收紧脱敏字段允许清单。
UPDATE organizations
SET redaction_fields_json = COALESCE(
  (
    SELECT json_group_array(value)
    FROM json_each(organizations.redaction_fields_json)
    WHERE value IN ('fullName', 'shortName', 'superiors', 'departments', 'leaders')
  ),
  '[]'
);
