# The shared object storage arm: a disposable MemoryDB cluster for the WAL and
# an S3 bucket for published snapshots and recovery images.
#
# This is the only live coverage of two contracts the local Redis gate can only
# imitate: MemoryDB's durable acknowledgment across a managed failover, and
# conditional writes on real S3. `var.object` therefore defaults to true for the
# same reason `var.eks` does. `YESNO_AWS_OBJECT=0` turns it off.
#
# The cluster is a plain single-Region one, which `RedisKv::connect_memorydb`
# requires and cannot check itself. It has exactly one shard, so the failover
# the gate forces always hits the shard under test, and one replica in a second
# zone, which FailoverShard requires.

# MemoryDB places the replica in another zone. Not `runner_b`, which exists
# only with the EKS arm.
resource "aws_subnet" "object_b" {
  count = var.object ? 1 : 0

  vpc_id            = aws_vpc.this.id
  availability_zone = data.aws_availability_zones.available.names[1]
  cidr_block        = "10.137.3.0/24"
}

resource "aws_memorydb_subnet_group" "object" {
  count = var.object ? 1 : 0

  name       = "yo-${var.run_id}"
  subnet_ids = [aws_subnet.runner.id, aws_subnet.object_b[0].id]
}

resource "aws_security_group" "object" {
  count = var.object ? 1 : 0

  name_prefix = "yesno-e2e-memorydb-"
  description = "MemoryDB, reachable from the runner alone"
  vpc_id      = aws_vpc.this.id
}

resource "aws_vpc_security_group_ingress_rule" "object_from_runner" {
  count = var.object ? 1 : 0

  security_group_id            = aws_security_group.object[0].id
  referenced_security_group_id = aws_security_group.runner.id
  from_port                    = 6379
  to_port                      = 6379
  ip_protocol                  = "tcp"
}

resource "aws_memorydb_cluster" "object" {
  count = var.object ? 1 : 0

  # Forty characters at most, and a run id can take thirty-two.
  name                   = "yo-${var.run_id}"
  node_type              = "db.t4g.small"
  engine_version         = "7.1"
  num_shards             = 1
  num_replicas_per_shard = 1
  tls_enabled            = true
  # No password, on purpose. The security group admits only the runner, and
  # a password would have to pass through the state file and Systems Manager.
  # Authentication and command permissions are covered by scripts/gate-redis.sh.
  acl_name                 = "open-access"
  subnet_group_name        = aws_memorydb_subnet_group.object[0].name
  security_group_ids       = [aws_security_group.object[0].id]
  snapshot_retention_limit = 0
}

resource "aws_s3_bucket" "object" {
  count = var.object ? 1 : 0

  bucket = "yesno-e2e-${var.run_id}"
  # The fixtures leave objects behind, and a bucket that is not empty would
  # keep `terraform destroy` from finishing.
  force_destroy = true
}

data "aws_iam_policy_document" "runner_object" {
  count = var.object ? 1 : 0

  statement {
    sid       = "UseTheRunsBucket"
    actions   = ["s3:ListBucket"]
    resources = [aws_s3_bucket.object[0].arn]
  }

  statement {
    sid       = "UseTheRunsObjects"
    actions   = ["s3:DeleteObject", "s3:GetObject", "s3:PutObject"]
    resources = ["${aws_s3_bucket.object[0].arn}/*"]
  }

  statement {
    sid       = "FailOverOnlyThisCluster"
    actions   = ["memorydb:FailoverShard"]
    resources = [aws_memorydb_cluster.object[0].arn]
  }

  statement {
    sid       = "ObserveTheFailover"
    actions   = ["memorydb:DescribeEvents"]
    resources = ["*"]
  }
}

resource "aws_iam_role_policy" "runner_object" {
  count = var.object ? 1 : 0

  name_prefix = "yesno-e2e-object-"
  role        = aws_iam_role.runner.id
  policy      = data.aws_iam_policy_document.runner_object[0].json
}
