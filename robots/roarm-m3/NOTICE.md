# RoArm-M3 model notice

The primitive RoArm-M3 model in this directory is derived from
[SamKo88927/roarm-mcp](https://github.com/SamKo88927/roarm-mcp), revision
`d4bc56a5e0fc63b9ba98407702719eb9bbce475a`, file
`src/roarm_mcp/model.py`.

That project is licensed under the Apache License 2.0. The license text is in
[LICENSE.txt](LICENSE.txt).

The kinematic tree and joint ranges follow that source. The geometry is a
primitive simulation shell. The source notes that its tool position matched the
firmware within 3 mm at three poses on one arm.

The RoArm-M3 name and the physical design belong to Waveshare.

The visual meshes in `meshes/` are downloaded from the Waveshare ROS2 workspace,
[waveshareteam/roarm_ws](https://github.com/waveshareteam/roarm_ws), revision
`40dbd84b553695212fab713e8465f817ba95454d`, directory
`src/roarm_main/roarm_description/meshes/roarm_m3`. That repository declares no
license. The files are not redistributed with RUA. `meshes.lock` records their
SHA-256 digests. Delete the directory or keep it local before you publish a
build.
